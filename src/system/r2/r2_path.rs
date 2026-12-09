use crate::system::r2::sdk_message;
use crate::{Error, Operation, StoragePath};
use aws_config::{BehaviorVersion, Region};
use aws_sdk_s3::config::Credentials;
use aws_sdk_s3::error::ProvideErrorMetadata;
use aws_sdk_s3::Client;
use dashmap::DashMap;
use std::sync::LazyLock;
use tokio::runtime::{Builder, Runtime};

/// The credentials set for each Cloudflare R2 account. `(account_id -> credentials)`.
static R2_CREDENTIALS: LazyLock<DashMap<String, Credentials>> = LazyLock::new(DashMap::new);

/// The global Cloudflare R2 `Client` map. `(endpoint -> (credentials, client))`.
///
/// # Note
/// - The credentials are the ones set for the account when the client was made.
/// - They are `None` for a client with the default AWS credentials.
static R2_CLIENTS: LazyLock<DashMap<String, (Option<Credentials>, Client)>> =
    LazyLock::new(DashMap::new);

/// Runs the SDK's async calls behind the sync API.
pub(in crate::system::r2) static RUNTIME: LazyLock<Runtime> = LazyLock::new(|| {
    Builder::new_multi_thread()
        .enable_all()
        .build()
        .expect("failed to build tokio runtime")
});

/// A Cloudflare R2 path.
#[must_use]
#[derive(Copy, Clone, Ord, PartialOrd, Eq, PartialEq, Hash, Debug)]
pub(crate) struct R2Path<'a> {
    pub(in crate::system::r2) path: &'a StoragePath,
    pub(in crate::system::r2) endpoint: &'a str,
    pub(in crate::system::r2) bucket: &'a str,
    pub(in crate::system::r2) key: &'a str,
}

impl<'a> R2Path<'a> {
    //! Constants

    /// The `https://` path prefix. (all paths must use `https`)
    const HTTPS_PREFIX: &'static str = "https://";

    /// The Cloudflare R2 host after the account id and the optional jurisdiction.
    const R2_HOST: &'static str = ".r2.cloudflarestorage.com";
}

impl<'a> R2Path<'a> {
    //! Parse

    /// Checks if the `path` is a URL on the Cloudflare R2 host.
    ///
    /// # Note
    /// - It only checks the scheme and host. `parse` can still reject the path.
    pub(crate) fn is_r2_url(path: &str) -> bool {
        let rest: &str = match path.split_once("://") {
            Some(("http" | "https", rest)) => rest,
            _ => return false,
        };
        let host: &str = rest.split_once('/').map_or(rest, |(host, _)| host);
        host.ends_with(Self::R2_HOST)
    }

    /// Gets the base length of the Cloudflare R2 `path`.
    ///
    /// # Note
    /// - It is `None` if the `path` is not a valid Cloudflare R2 path.
    pub(crate) fn base_len(path: &str) -> Option<usize> {
        Self::parse_parts(path).map(|(_, _, key)| path.len() - key.len())
    }

    /// Splits the `path` into its endpoint, bucket and key.
    ///
    /// # Note
    /// - It is `None` if the `path` is not a valid Cloudflare R2 path.
    /// - The endpoint is the scheme and host, like `https://{account}.eu.r2.cloudflarestorage.com`.
    fn parse_parts(path: &str) -> Option<(&str, &str, &str)> {
        let s: &str = path.strip_prefix(Self::HTTPS_PREFIX)?;
        let (host, s) = s.split_once('/')?;
        let subdomain: &str = host.strip_suffix(Self::R2_HOST)?;
        let (bucket, key) = s.split_once('/')?;
        if Self::is_subdomain(subdomain) && Self::is_bucket(bucket) {
            let endpoint: &str = &path[..Self::HTTPS_PREFIX.len() + host.len()];
            Some((endpoint, bucket, key))
        } else {
            None
        }
    }

    /// Checks if the `subdomain` is an R2 account id, with an optional jurisdiction like `eu`.
    fn is_subdomain(subdomain: &str) -> bool {
        match subdomain.split_once('.') {
            Some((account_id, jurisdiction)) => {
                Self::is_host_label(account_id) && Self::is_host_label(jurisdiction)
            }
            None => Self::is_host_label(subdomain),
        }
    }

    /// Checks if the `label` can be one label of the endpoint's host.
    ///
    /// # Note
    /// - Anything but letters and digits could send the signed requests to another host.
    fn is_host_label(label: &str) -> bool {
        !label.is_empty() && label.bytes().all(|b| b.is_ascii_alphanumeric())
    }

    /// Checks if the `bucket` can be an R2 bucket name.
    ///
    /// # Note
    /// - R2 bucket names hold only lowercase letters, digits and hyphens.
    fn is_bucket(bucket: &str) -> bool {
        !bucket.is_empty()
            && bucket
                .bytes()
                .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-')
    }
}

impl<'a> R2Path<'a> {
    //! Construction

    /// Creates the [R2Path].
    ///
    /// # Note
    /// - It is `None` if the `path` is not a valid Cloudflare R2 path.
    pub(crate) fn new(path: &'a StoragePath) -> Option<Self> {
        Self::parse_parts(path.path()).map(|(endpoint, bucket, key)| Self {
            path,
            endpoint,
            bucket,
            key,
        })
    }
}

impl<'a> R2Path<'a> {
    //! Client

    /// Sets the credentials of the `account_id`.
    pub(crate) fn set_credentials(account_id: &str, access_key_id: &str, secret_access_key: &str) {
        let credentials: Credentials =
            Credentials::new(access_key_id, secret_access_key, None, None, "file-storage");
        R2_CREDENTIALS.insert(account_id.to_string(), credentials);
    }

    /// Gets the credentials set for the account of the `endpoint`.
    fn credentials(endpoint: &str) -> Option<Credentials> {
        let host: &str = endpoint.strip_prefix(Self::HTTPS_PREFIX)?;
        let account_id: &str = host.split_once('.')?.0;
        R2_CREDENTIALS
            .get(account_id)
            .map(|entry| entry.value().clone())
    }

    /// Gets the client for the `endpoint`.
    ///
    /// # Note
    /// - A client is made again once its account's credentials change.
    pub(crate) async fn get_client(endpoint: &str) -> Client {
        let credentials: Option<Credentials> = Self::credentials(endpoint);
        if let Some(entry) = R2_CLIENTS.get(endpoint) {
            let (client_credentials, client) = entry.value();
            if *client_credentials == credentials {
                return client.clone();
            }
        }
        let client: Client = Self::create_client(endpoint, credentials.clone()).await;
        R2_CLIENTS.insert(endpoint.to_string(), (credentials, client.clone()));
        client
    }

    /// Creates a client for the `endpoint`.
    ///
    /// # Note
    /// - Without `credentials` it loads the default AWS credentials.
    async fn create_client(endpoint: &str, credentials: Option<Credentials>) -> Client {
        let mut builder: aws_sdk_s3::config::Builder = aws_sdk_s3::config::Builder::from(
            &aws_config::load_defaults(BehaviorVersion::latest()).await,
        )
        .endpoint_url(endpoint)
        .region(Region::new("auto"));
        if let Some(credentials) = credentials {
            builder = builder.credentials_provider(credentials);
        }
        Client::from_conf(builder.build())
    }
}

impl<'a> R2Path<'a> {
    //! Errors

    /// Creates an error for the `operation` from an SDK `error`.
    pub(in crate::system::r2) fn sdk_error<E>(self, operation: Operation, error: E) -> Error
    where
        E: ProvideErrorMetadata + std::error::Error,
    {
        Error::from_message(self.path.clone(), operation, sdk_message(&error))
    }
}

#[cfg(test)]
mod tests {
    use crate::R2Path;

    #[test]
    fn parse_parts() {
        let endpoint: &str = "https://account.r2.cloudflarestorage.com";
        let eu_endpoint: &str = "https://account.eu.r2.cloudflarestorage.com";
        let test_cases: [(&str, (&str, &str, &str)); 3] = [
            (
                "https://account.r2.cloudflarestorage.com/bucket/folder/file.txt",
                (endpoint, "bucket", "folder/file.txt"),
            ),
            (
                "https://account.r2.cloudflarestorage.com/bucket/",
                (endpoint, "bucket", ""),
            ),
            (
                "https://account.eu.r2.cloudflarestorage.com/bucket/file.txt",
                (eu_endpoint, "bucket", "file.txt"),
            ),
        ];
        for (path, expected) in test_cases {
            assert_eq!(R2Path::parse_parts(path), Some(expected), "{path}");
        }
    }

    #[test]
    fn parse_parts_not_r2() {
        let paths: [&str; 12] = [
            // The bucket must end with a slash.
            "https://account.r2.cloudflarestorage.com/bucket",
            "https://account.example.com/bucket/",
            "http://account.r2.cloudflarestorage.com/bucket/",
            "/unix/path",
            // The account id must not name another host.
            "https://evil/x.r2.cloudflarestorage.com/bucket/",
            "https://.r2.cloudflarestorage.com/bucket/",
            // The jurisdiction must be one label of letters and digits.
            "https://account.eu.x.r2.cloudflarestorage.com/bucket/",
            "https://account..r2.cloudflarestorage.com/bucket/",
            "https://account.e-u.r2.cloudflarestorage.com/bucket/",
            "https://.eu.r2.cloudflarestorage.com/bucket/",
            // The bucket must be a valid R2 bucket name.
            "https://account.r2.cloudflarestorage.com/Bucket/",
            "https://account.r2.cloudflarestorage.com//",
        ];
        for path in paths {
            assert_eq!(R2Path::parse_parts(path), None, "{path}");
        }
    }

    #[test]
    fn is_r2_url() {
        for path in [
            "https://account.r2.cloudflarestorage.com/bucket/",
            "https://account.eu.r2.cloudflarestorage.com/bucket/",
            "https://account.r2.cloudflarestorage.com/bucket",
            "https://account.r2.cloudflarestorage.com",
            "http://account.r2.cloudflarestorage.com/bucket/",
            "https://.r2.cloudflarestorage.com/bucket/",
            "https://account.r2.cloudflarestorage.com/Bucket/",
        ] {
            assert!(R2Path::is_r2_url(path), "{path}");
        }
        for path in [
            "https://example.com/bucket/",
            "https://evil/x.r2.cloudflarestorage.com/bucket/",
            "ftp://account.r2.cloudflarestorage.com/bucket/",
            "/unix/path",
            "",
        ] {
            assert!(!R2Path::is_r2_url(path), "{path}");
        }
    }

    #[test]
    fn credentials() {
        R2Path::set_credentials("credentialstest", "key", "secret");
        let test_cases: [(&str, bool); 3] = [
            ("https://credentialstest.r2.cloudflarestorage.com", true),
            ("https://credentialstest.eu.r2.cloudflarestorage.com", true),
            ("https://other.r2.cloudflarestorage.com", false),
        ];
        for (endpoint, expected) in test_cases {
            assert_eq!(
                R2Path::credentials(endpoint).is_some(),
                expected,
                "{endpoint}"
            );
        }
    }

    #[test]
    fn base_len() {
        let path: &str = "https://account.r2.cloudflarestorage.com/bucket/file.txt";
        assert_eq!(R2Path::base_len(path), Some(path.len() - "file.txt".len()));
        assert_eq!(R2Path::base_len("/unix/path"), None);
    }
}

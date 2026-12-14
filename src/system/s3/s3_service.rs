use aws_config::{BehaviorVersion, Region, SdkConfig};
use aws_sdk_s3::config::{Builder, Credentials};
use aws_sdk_s3::Client;
use dashmap::DashMap;
use std::hash::{Hash, Hasher};
use std::sync::LazyLock;

/// The credentials set for each Cloudflare R2 account. `(lowercase account_id -> credentials)`.
#[cfg(feature = "r2")]
static R2_CREDENTIALS: LazyLock<DashMap<String, Credentials>> = LazyLock::new(DashMap::new);

/// The credentials set for each AWS S3 region. `(lowercase region -> credentials)`.
#[cfg(feature = "s3")]
static AWS_CREDENTIALS: LazyLock<DashMap<String, Credentials>> = LazyLock::new(DashMap::new);

/// The global `Client` map. `(lowercase service key -> (credentials, client))`.
///
/// # Note
/// - The key is the lowercase R2 endpoint or the AWS region. They cannot collide.
/// - The credentials are the ones set for the service when the client was made.
/// - They are `None` for a client with the default AWS credentials.
static CLIENTS: LazyLock<DashMap<String, (Option<Credentials>, Client)>> =
    LazyLock::new(DashMap::new);

/// The service that holds an S3 path.
#[derive(Copy, Clone, Debug)]
pub(crate) enum S3Service<'a> {
    /// A Cloudflare R2 account, at an `endpoint` like `https://{account}.r2.cloudflarestorage.com`.
    #[cfg(feature = "r2")]
    R2 { endpoint: &'a str },

    /// An AWS S3 `region`, like `us-east-1`.
    #[cfg(feature = "s3")]
    Aws { region: &'a str },
}

impl PartialEq for S3Service<'_> {
    fn eq(&self, other: &Self) -> bool {
        match (*self, *other) {
            #[cfg(feature = "r2")]
            (Self::R2 { endpoint: a }, Self::R2 { endpoint: b }) => a.eq_ignore_ascii_case(b),
            #[cfg(feature = "s3")]
            (Self::Aws { region: a }, Self::Aws { region: b }) => a == b,
            #[cfg(all(feature = "r2", feature = "s3"))]
            _ => false,
        }
    }
}

impl Eq for S3Service<'_> {}

impl Hash for S3Service<'_> {
    fn hash<H: Hasher>(&self, state: &mut H) {
        std::mem::discriminant(self).hash(state);
        match *self {
            #[cfg(feature = "r2")]
            Self::R2 { endpoint } => {
                for byte in endpoint.bytes() {
                    byte.to_ascii_lowercase().hash(state);
                }
            }
            #[cfg(feature = "s3")]
            Self::Aws { region } => region.hash(state),
        }
    }
}

impl<'a> S3Service<'a> {
    //! Properties

    /// Gets the normalized key of the service's client.
    fn key(self) -> String {
        match self {
            #[cfg(feature = "r2")]
            Self::R2 { endpoint } => endpoint.to_ascii_lowercase(),
            #[cfg(feature = "s3")]
            Self::Aws { region } => region.to_string(),
        }
    }
}

impl S3Service<'_> {
    //! Credentials

    /// Sets the credentials of the Cloudflare R2 `account_id`.
    #[cfg(feature = "r2")]
    pub(crate) fn set_r2_credentials(
        account_id: &str,
        access_key_id: &str,
        secret_access_key: &str,
        session_token: Option<&str>,
    ) {
        let account_id: String = account_id.to_ascii_lowercase();
        let credentials: Credentials = Credentials::new(
            access_key_id,
            secret_access_key,
            session_token.map(String::from),
            None,
            "file-storage",
        );
        R2_CREDENTIALS.insert(account_id.clone(), credentials);
        let prefix: String = format!("https://{}.", account_id);
        CLIENTS.retain(|key, _| !key.starts_with(&prefix));
    }

    /// Clears the credentials stored for the Cloudflare R2 `account_id`.
    #[cfg(feature = "r2")]
    pub(crate) fn clear_r2_credentials(account_id: &str) {
        let account_id: String = account_id.to_ascii_lowercase();
        R2_CREDENTIALS.remove(&account_id);
        let prefix: String = format!("https://{}.", account_id);
        CLIENTS.retain(|key, _| !key.starts_with(&prefix));
    }

    /// Sets the credentials of the AWS S3 `region`.
    #[cfg(feature = "s3")]
    pub(crate) fn set_aws_credentials(
        region: &str,
        access_key_id: &str,
        secret_access_key: &str,
        session_token: Option<&str>,
    ) {
        let region: String = region.to_ascii_lowercase();
        let credentials: Credentials = Credentials::new(
            access_key_id,
            secret_access_key,
            session_token.map(String::from),
            None,
            "file-storage",
        );
        AWS_CREDENTIALS.insert(region.clone(), credentials);
        CLIENTS.remove(&region);
    }

    /// Clears the credentials stored for the AWS S3 `region`.
    #[cfg(feature = "s3")]
    pub(crate) fn clear_aws_credentials(region: &str) {
        let region: String = region.to_ascii_lowercase();
        AWS_CREDENTIALS.remove(&region);
        CLIENTS.remove(&region);
    }

    /// Gets the credentials set for the service.
    ///
    /// # Note
    /// - It is `None` for the default AWS credentials.
    pub(in crate::system::s3) fn credentials(self) -> Option<Credentials> {
        match self {
            #[cfg(feature = "r2")]
            Self::R2 { endpoint } => {
                let host: &str = endpoint.strip_prefix("https://")?;
                let account_id: String = host.split_once('.')?.0.to_ascii_lowercase();
                R2_CREDENTIALS
                    .get(&account_id)
                    .map(|entry| entry.value().clone())
            }
            #[cfg(feature = "s3")]
            Self::Aws { region } => AWS_CREDENTIALS
                .get(&region.to_ascii_lowercase())
                .map(|entry| entry.value().clone()),
        }
    }
}

impl S3Service<'_> {
    //! Client

    /// Gets the client for the service.
    ///
    /// # Note
    /// - A client is made again once its credentials change.
    pub(in crate::system::s3) async fn client(self) -> Client {
        let key: String = self.key();
        let credentials: Option<Credentials> = self.credentials();
        if let Some(entry) = CLIENTS.get(&key) {
            let (client_credentials, client) = entry.value();
            if *client_credentials == credentials {
                return client.clone();
            }
        }
        let client: Client = self.create_client(credentials.clone()).await;
        if self.credentials() == credentials {
            CLIENTS.insert(key, (credentials, client.clone()));
        }
        client
    }

    /// Creates a client for the service.
    ///
    /// # Note
    /// - The region is passed to `aws_config::defaults` so it does not probe EC2 IMDS.
    /// - AWS S3 clears any inherited `AWS_ENDPOINT_URL` so requests reach AWS S3.
    /// - Without `credentials` it loads the default AWS credentials.
    async fn create_client(self, credentials: Option<Credentials>) -> Client {
        let region: Region = match self {
            #[cfg(feature = "r2")]
            Self::R2 { .. } => Region::new("auto"),
            #[cfg(feature = "s3")]
            Self::Aws { region } => Region::new(region.to_string()),
        };
        let mut loader = aws_config::defaults(BehaviorVersion::latest()).region(region);
        if let Some(credentials) = credentials {
            loader = loader.credentials_provider(credentials);
        }
        let defaults: SdkConfig = loader.load().await;
        let mut builder: Builder = Builder::from(&defaults);
        match self {
            #[cfg(feature = "r2")]
            Self::R2 { endpoint } => {
                builder.set_endpoint_url(Some(endpoint.to_string()));
            }
            #[cfg(feature = "s3")]
            Self::Aws { .. } => {
                builder.set_endpoint_url(None);
            }
        }
        Client::from_conf(builder.build())
    }
}

#[cfg(test)]
mod tests {
    use super::S3Service;

    #[cfg(feature = "r2")]
    #[test]
    fn r2_credentials_and_clear() {
        S3Service::set_r2_credentials("CredentialsTest", "key", "secret", Some("tok"));
        let test_cases: [(&str, bool); 4] = [
            ("https://credentialstest.r2.cloudflarestorage.com", true),
            ("https://CREDENTIALSTEST.r2.cloudflarestorage.com", true),
            ("https://credentialstest.EU.r2.cloudflarestorage.com", true),
            ("https://other.r2.cloudflarestorage.com", false),
        ];
        for (endpoint, expected) in test_cases {
            let service: S3Service = S3Service::R2 { endpoint };
            let creds = service.credentials();
            assert_eq!(creds.is_some(), expected, "{endpoint}");
            if let Some(creds) = creds {
                assert_eq!(creds.session_token(), Some("tok"));
            }
        }
        S3Service::clear_r2_credentials("CREDENTIALSTEST");
        let service: S3Service = S3Service::R2 {
            endpoint: "https://credentialstest.r2.cloudflarestorage.com",
        };
        assert!(service.credentials().is_none());
    }

    #[cfg(feature = "r2")]
    #[test]
    fn r2_service_eq_ignores_ascii_case() {
        let lower: S3Service = S3Service::R2 {
            endpoint: "https://account.eu.r2.cloudflarestorage.com",
        };
        let upper: S3Service = S3Service::R2 {
            endpoint: "https://ACCOUNT.EU.r2.cloudflarestorage.com",
        };
        assert_eq!(lower, upper);
        assert_eq!(lower.key(), upper.key());
    }

    #[cfg(feature = "s3")]
    #[test]
    fn aws_credentials_and_clear() {
        S3Service::set_aws_credentials("US-EAST-1", "key", "secret", Some("tok"));
        let east: S3Service = S3Service::Aws {
            region: "us-east-1",
        };
        let west: S3Service = S3Service::Aws {
            region: "us-west-2",
        };
        let creds = east.credentials().unwrap();
        assert_eq!(creds.access_key_id(), "key");
        assert_eq!(creds.session_token(), Some("tok"));
        assert!(west.credentials().is_none());

        S3Service::clear_aws_credentials("us-east-1");
        assert!(east.credentials().is_none());
    }
}

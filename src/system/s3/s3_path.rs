use crate::system::s3::{sdk_message, S3Service};
use crate::{Error, Operation, StoragePath};
use aws_sdk_s3::error::ProvideErrorMetadata;
use aws_sdk_s3::Client;
use std::sync::LazyLock;
use tokio::runtime::{Builder, Runtime};

/// Runs the SDK's async calls behind the sync API.
pub(in crate::system::s3) static RUNTIME: LazyLock<Runtime> = LazyLock::new(|| {
    Builder::new_multi_thread()
        .enable_all()
        .build()
        .expect("failed to build tokio runtime")
});

/// A path on a service with the S3 API, such as Cloudflare R2 or AWS S3.
#[must_use]
#[derive(Copy, Clone, Eq, PartialEq, Hash, Debug)]
pub(crate) struct S3Path<'a> {
    pub(in crate::system::s3) path: &'a StoragePath,
    pub(in crate::system::s3) service: S3Service<'a>,
    pub(in crate::system::s3) bucket: &'a str,
    pub(in crate::system::s3) key: &'a str,
}

impl<'a> S3Path<'a> {
    //! Constants

    /// The `https://` path prefix. (all paths must use `https`)
    const HTTPS_PREFIX: &'static str = "https://";

    /// The Cloudflare R2 host after the account id and the optional jurisdiction.
    const R2_HOST: &'static str = ".r2.cloudflarestorage.com";

    /// The AWS host after the bucket, `s3` and the region.
    const AWS_HOST: &'static str = ".amazonaws.com";
}

impl<'a> S3Path<'a> {
    //! Parse

    /// Checks if the `path` is a URL on a Cloudflare R2 or AWS S3 host.
    ///
    /// # Note
    /// - It only checks the scheme and host. `parse` can still reject the path.
    /// - Each host needs its feature, `r2` or `s3`.
    pub(crate) fn is_s3_url(path: &str) -> bool {
        let rest: &str = match path.split_once("://") {
            Some(("http" | "https", rest)) => rest,
            _ => return false,
        };
        let authority: &str = rest.split(['/', '?', '#']).next().unwrap_or(rest);
        let host: &str = authority
            .split_once(':')
            .map_or(authority, |(host, _)| host);
        Self::is_s3_host(host)
    }

    /// Checks if the `host` is a Cloudflare R2 or AWS S3 host.
    ///
    /// # Note
    /// - An AWS host is an S3 host when one of its labels is `s3`.
    fn is_s3_host(host: &str) -> bool {
        let is_r2: bool = cfg!(feature = "r2") && host.ends_with(Self::R2_HOST);
        let is_aws: bool = cfg!(feature = "s3")
            && host
                .strip_suffix(Self::AWS_HOST)
                .is_some_and(|subdomain| subdomain.split('.').any(|label| label == "s3"));
        is_r2 || is_aws
    }

    /// Gets the base length of the S3 `path`.
    ///
    /// # Note
    /// - It is `None` if the `path` is not a valid S3 path.
    pub(crate) fn base_len(path: &str) -> Option<usize> {
        Self::parse_parts(path).map(|(_, _, key)| path.len() - key.len())
    }

    /// Splits the `path` into its service, bucket and key.
    ///
    /// # Note
    /// - It is `None` if the `path` is not a valid S3 path.
    fn parse_parts(path: &str) -> Option<(S3Service<'_>, &str, &str)> {
        let (host, rest) = path.strip_prefix(Self::HTTPS_PREFIX)?.split_once('/')?;

        #[cfg(feature = "r2")]
        if let Some(subdomain) = host.strip_suffix(Self::R2_HOST) {
            let endpoint: &str = &path[..Self::HTTPS_PREFIX.len() + host.len()];
            return Self::parse_r2(endpoint, subdomain, rest);
        }

        #[cfg(feature = "s3")]
        if let Some(subdomain) = host.strip_suffix(Self::AWS_HOST) {
            return Self::parse_aws(subdomain, rest);
        }

        None
    }

    /// Splits the `rest` of a Cloudflare R2 path after its host into its bucket and key.
    ///
    /// # Note
    /// - The `endpoint` is the scheme and host, like `https://{account}.r2.cloudflarestorage.com`.
    /// - The `subdomain` is the host before `R2_HOST`.
    #[cfg(feature = "r2")]
    fn parse_r2<'p>(
        endpoint: &'p str,
        subdomain: &str,
        rest: &'p str,
    ) -> Option<(S3Service<'p>, &'p str, &'p str)> {
        let (bucket, key) = rest.split_once('/')?;
        let valid: bool = Self::is_r2_subdomain(subdomain) && Self::is_name(bucket);
        valid.then_some((S3Service::R2 { endpoint }, bucket, key))
    }

    /// Checks if the `subdomain` is an R2 account id, with an optional jurisdiction like `eu`.
    #[cfg(feature = "r2")]
    fn is_r2_subdomain(subdomain: &str) -> bool {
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
    #[cfg(feature = "r2")]
    fn is_host_label(label: &str) -> bool {
        !label.is_empty() && label.bytes().all(|b| b.is_ascii_alphanumeric())
    }

    /// Parses the `subdomain` of an AWS S3 path, like `{bucket}.s3.{region}`.
    ///
    /// # Note
    /// - The `key` is the rest of the path after the host.
    #[cfg(feature = "s3")]
    fn parse_aws<'p>(
        subdomain: &'p str,
        key: &'p str,
    ) -> Option<(S3Service<'p>, &'p str, &'p str)> {
        let (bucket, region) = subdomain.split_once(".s3.")?;
        let valid: bool = Self::is_name(bucket) && Self::is_name(region);
        valid.then_some((S3Service::Aws { region }, bucket, key))
    }

    /// Checks if the `name` can be a bucket name or an AWS region.
    ///
    /// # Note
    /// - It holds 3 to 63 lowercase letters, digits and hyphens.
    /// - It must start and end with a letter or digit.
    /// - AWS allows dots in some bucket names, but they break the bucket's TLS certificate.
    fn is_name(name: &str) -> bool {
        let bytes: &[u8] = name.as_bytes();
        let is_alnum = |b: u8| b.is_ascii_lowercase() || b.is_ascii_digit();
        (3..=63).contains(&bytes.len())
            && is_alnum(bytes[0])
            && is_alnum(bytes[bytes.len() - 1])
            && bytes.iter().all(|&b| is_alnum(b) || b == b'-')
    }
}

impl<'a> S3Path<'a> {
    //! Construction

    /// Creates the [S3Path].
    ///
    /// # Note
    /// - It is `None` if the `path` is not a valid S3 path.
    pub(crate) fn new(path: &'a StoragePath) -> Option<Self> {
        Self::parse_parts(path.as_str()).map(|(service, bucket, key)| Self {
            path,
            service,
            bucket,
            key,
        })
    }

    /// Checks if `self` and `other` refer to the same S3 object.
    pub(crate) fn is_same_object(self, other: S3Path<'_>) -> bool {
        self.service == other.service && self.bucket == other.bucket && self.key == other.key
    }
}

impl<'a> S3Path<'a> {
    //! Client

    /// Gets the client for the path's service.
    pub(in crate::system::s3) async fn client(self) -> Client {
        self.service.client().await
    }
}

impl<'a> S3Path<'a> {
    //! Errors

    /// Creates an error for the `operation` from an SDK `error`.
    pub(in crate::system::s3) fn sdk_error<E>(self, operation: Operation, error: E) -> Error
    where
        E: ProvideErrorMetadata + std::error::Error,
    {
        Error::from_message(self.path.clone(), operation, sdk_message(&error))
    }
}

#[cfg(test)]
mod tests {
    use crate::system::s3::S3Service;
    use crate::S3Path;

    #[test]
    #[cfg(feature = "r2")]
    fn parse_parts_r2() {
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
        for (path, (endpoint, bucket, key)) in test_cases {
            let expected: (S3Service, &str, &str) = (S3Service::R2 { endpoint }, bucket, key);
            assert_eq!(S3Path::parse_parts(path), Some(expected), "{path}");
        }
    }

    #[test]
    #[cfg(feature = "s3")]
    fn parse_parts_aws() {
        let test_cases: [(&str, (&str, &str, &str)); 3] = [
            (
                "https://bucket.s3.us-east-1.amazonaws.com/folder/file.txt",
                ("us-east-1", "bucket", "folder/file.txt"),
            ),
            (
                "https://bucket.s3.eu-west-2.amazonaws.com/",
                ("eu-west-2", "bucket", ""),
            ),
            (
                "https://s3a.s3.us-east-1.amazonaws.com/file.txt",
                ("us-east-1", "s3a", "file.txt"),
            ),
        ];
        for (path, (region, bucket, key)) in test_cases {
            let expected: (S3Service, &str, &str) = (S3Service::Aws { region }, bucket, key);
            assert_eq!(S3Path::parse_parts(path), Some(expected), "{path}");
        }
    }

    #[test]
    #[cfg(feature = "r2")]
    fn parse_parts_not_r2() {
        let long_bucket: String = format!(
            "https://account.r2.cloudflarestorage.com/{}/",
            "a".repeat(64)
        );
        let paths: [&str; 16] = [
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
            // The bucket must be a valid bucket name.
            "https://account.r2.cloudflarestorage.com/Bucket/",
            "https://account.r2.cloudflarestorage.com//",
            "https://account.r2.cloudflarestorage.com/ab/",
            "https://account.r2.cloudflarestorage.com/-bucket/",
            "https://account.r2.cloudflarestorage.com/bucket-/",
            &long_bucket,
        ];
        for path in paths {
            assert_eq!(S3Path::parse_parts(path), None, "{path}");
        }
    }

    #[test]
    #[cfg(feature = "s3")]
    fn parse_parts_not_aws() {
        let long_bucket: String = format!("https://{}.s3.us-east-1.amazonaws.com/", "a".repeat(64));
        let paths: [&str; 15] = [
            // The host must end with a slash.
            "https://bucket.s3.us-east-1.amazonaws.com",
            "http://bucket.s3.us-east-1.amazonaws.com/",
            // The region is required, in the host.
            "https://bucket.s3.amazonaws.com/",
            "https://s3.us-east-1.amazonaws.com/bucket/",
            "https://bucket.s3-us-east-1.amazonaws.com/",
            // The bucket and region must be valid names.
            "https://Bucket.s3.us-east-1.amazonaws.com/",
            "https://my.bucket.s3.us-east-1.amazonaws.com/",
            "https://.s3.us-east-1.amazonaws.com/",
            "https://bucket.s3..amazonaws.com/",
            "https://bucket.s3.dualstack.us-east-1.amazonaws.com/",
            "https://ab.s3.us-east-1.amazonaws.com/",
            "https://-bucket.s3.us-east-1.amazonaws.com/",
            "https://bucket-.s3.us-east-1.amazonaws.com/",
            &long_bucket,
            // The bucket must not name another host.
            "https://evil/x.s3.us-east-1.amazonaws.com/",
        ];
        for path in paths {
            assert_eq!(S3Path::parse_parts(path), None, "{path}");
        }
    }

    #[test]
    #[cfg(feature = "r2")]
    fn is_s3_url_r2() {
        for path in [
            "https://account.r2.cloudflarestorage.com/bucket/",
            "https://account.eu.r2.cloudflarestorage.com/bucket/",
            "https://account.r2.cloudflarestorage.com/bucket",
            "https://account.r2.cloudflarestorage.com",
            "http://account.r2.cloudflarestorage.com/bucket/",
            "https://.r2.cloudflarestorage.com/bucket/",
            "https://account.r2.cloudflarestorage.com/Bucket/",
            "https://account.r2.cloudflarestorage.com:443/bucket/",
            "https://account.r2.cloudflarestorage.com?x",
        ] {
            assert!(S3Path::is_s3_url(path), "{path}");
        }
        for path in [
            "https://evil/x.r2.cloudflarestorage.com/bucket/",
            "ftp://account.r2.cloudflarestorage.com/bucket/",
        ] {
            assert!(!S3Path::is_s3_url(path), "{path}");
        }
    }

    #[test]
    #[cfg(feature = "s3")]
    fn is_s3_url_aws() {
        for path in [
            "https://bucket.s3.us-east-1.amazonaws.com/key",
            "https://bucket.s3.us-east-1.amazonaws.com",
            "http://bucket.s3.us-east-1.amazonaws.com/",
            "https://bucket.s3.amazonaws.com/",
            "https://s3.us-east-1.amazonaws.com/bucket/",
            "https://Bucket.s3.us-east-1.amazonaws.com/",
            "https://bucket.s3.us-east-1.amazonaws.com:443/",
            "https://bucket.s3.us-east-1.amazonaws.com?x",
        ] {
            assert!(S3Path::is_s3_url(path), "{path}");
        }
        for path in [
            "https://sqs.us-east-1.amazonaws.com/queue",
            "https://bucket.s3-us-east-1.amazonaws.com/",
            "https://evil/x.s3.us-east-1.amazonaws.com/",
            "ftp://bucket.s3.us-east-1.amazonaws.com/",
        ] {
            assert!(!S3Path::is_s3_url(path), "{path}");
        }
    }

    #[test]
    fn is_s3_url_other() {
        for path in ["https://example.com/bucket/", "/unix/path", ""] {
            assert!(!S3Path::is_s3_url(path), "{path}");
        }
    }

    #[test]
    #[cfg(feature = "r2")]
    fn base_len_r2() {
        let path: &str = "https://account.r2.cloudflarestorage.com/bucket/file.txt";
        assert_eq!(S3Path::base_len(path), Some(path.len() - "file.txt".len()));
    }

    #[test]
    #[cfg(feature = "s3")]
    fn base_len_aws() {
        let path: &str = "https://bucket.s3.us-east-1.amazonaws.com/file.txt";
        assert_eq!(S3Path::base_len(path), Some(path.len() - "file.txt".len()));
    }

    #[test]
    fn base_len_other() {
        assert_eq!(S3Path::base_len("/unix/path"), None);
    }
}

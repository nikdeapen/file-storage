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

/// The registered MinIO endpoints. `(normalized endpoint -> config)`.
#[cfg(feature = "minio")]
static MINIO_ENDPOINTS: LazyLock<DashMap<String, MinioConfig>> = LazyLock::new(DashMap::new);

/// The stored settings of a registered MinIO endpoint.
#[cfg(feature = "minio")]
#[derive(Clone, Eq, PartialEq, Debug)]
struct MinioConfig {
    region: String,
    credentials: Option<Credentials>,
}

/// A cached S3 client paired with the credentials and region it was built with.
struct CachedClient {
    credentials: Option<Credentials>,
    region: String,
    client: Client,
}

/// The global `Client` map. `(lowercase service key -> cached client)`.
///
/// # Note
/// - The key is the lowercase R2 endpoint, AWS region or `minio:{endpoint}`. They cannot collide.
static CLIENTS: LazyLock<DashMap<String, CachedClient>> = LazyLock::new(DashMap::new);

/// The service that holds an S3 path.
#[derive(Copy, Clone, Debug)]
pub(crate) enum S3Service<'a> {
    /// A Cloudflare R2 account, at an `endpoint` like `https://{account}.r2.cloudflarestorage.com`.
    #[cfg(feature = "r2")]
    R2 { endpoint: &'a str },

    /// An AWS S3 `region`, like `us-east-1`.
    #[cfg(feature = "s3")]
    Aws { region: &'a str },

    /// A registered MinIO `endpoint`, like `http://localhost:9000`.
    #[cfg(feature = "minio")]
    Minio { endpoint: &'a str },
}

impl PartialEq for S3Service<'_> {
    fn eq(&self, other: &Self) -> bool {
        #[allow(unreachable_patterns)]
        match (*self, *other) {
            #[cfg(feature = "r2")]
            (Self::R2 { endpoint: a }, Self::R2 { endpoint: b }) => a.eq_ignore_ascii_case(b),
            #[cfg(feature = "s3")]
            (Self::Aws { region: a }, Self::Aws { region: b }) => a == b,
            #[cfg(feature = "minio")]
            (Self::Minio { endpoint: a }, Self::Minio { endpoint: b }) => a.eq_ignore_ascii_case(b),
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
            #[cfg(feature = "minio")]
            Self::Minio { endpoint } => {
                for byte in endpoint.bytes() {
                    byte.to_ascii_lowercase().hash(state);
                }
            }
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
            #[cfg(feature = "minio")]
            Self::Minio { endpoint } => format!("minio:{}", endpoint.to_ascii_lowercase()),
        }
    }

    /// Gets the signing region of the service.
    fn region(self) -> String {
        match self {
            #[cfg(feature = "r2")]
            Self::R2 { .. } => "auto".to_string(),
            #[cfg(feature = "s3")]
            Self::Aws { region } => region.to_string(),
            #[cfg(feature = "minio")]
            Self::Minio { endpoint } => MINIO_ENDPOINTS
                .get(&endpoint.to_ascii_lowercase())
                .map_or_else(|| "us-east-1".to_string(), |entry| entry.region.clone()),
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

    /// Normalizes a MinIO `endpoint` URL like `http://localhost:9000`.
    #[cfg(feature = "minio")]
    fn normalize_minio_endpoint(endpoint: &str) -> Option<String> {
        let trimmed: &str = endpoint.strip_suffix('/').unwrap_or(endpoint);
        let (scheme, authority) = trimmed.split_once("://")?;
        let scheme: &str = if scheme.eq_ignore_ascii_case("https") {
            "https"
        } else if scheme.eq_ignore_ascii_case("http") {
            "http"
        } else {
            return None;
        };
        if authority.is_empty()
            || authority
                .bytes()
                .any(|b| b <= b' ' || matches!(b, b'/' | b'\\' | b'?' | b'#' | b'@'))
        {
            return None;
        }
        Some(format!("{scheme}://{}", authority.to_ascii_lowercase()))
    }

    /// Checks if the `endpoint` is a registered MinIO endpoint.
    #[cfg(feature = "minio")]
    pub(in crate::system::s3) fn is_minio_endpoint(endpoint: &str) -> bool {
        Self::normalize_minio_endpoint(endpoint)
            .is_some_and(|key| MINIO_ENDPOINTS.contains_key(&key))
    }

    /// Registers a MinIO `endpoint` with default region `us-east-1` if not already registered.
    #[cfg(feature = "minio")]
    pub(crate) fn register_minio_endpoint(endpoint: &str) {
        let Some(key) = Self::normalize_minio_endpoint(endpoint) else {
            return;
        };
        MINIO_ENDPOINTS.entry(key).or_insert_with(|| MinioConfig {
            region: "us-east-1".to_string(),
            credentials: None,
        });
    }

    /// Unregisters a MinIO `endpoint` and clears its stored credentials and cached client.
    #[cfg(feature = "minio")]
    pub(crate) fn unregister_minio_endpoint(endpoint: &str) {
        let Some(key) = Self::normalize_minio_endpoint(endpoint) else {
            return;
        };
        MINIO_ENDPOINTS.remove(&key);
        CLIENTS.remove(&format!("minio:{key}"));
    }

    /// Sets the credentials of a MinIO `endpoint`, registering it if needed.
    #[cfg(feature = "minio")]
    pub(crate) fn set_minio_credentials(
        endpoint: &str,
        access_key_id: &str,
        secret_access_key: &str,
        session_token: Option<&str>,
    ) {
        let Some(key) = Self::normalize_minio_endpoint(endpoint) else {
            return;
        };
        let credentials: Credentials = Credentials::new(
            access_key_id,
            secret_access_key,
            session_token.map(String::from),
            None,
            "file-storage",
        );
        MINIO_ENDPOINTS
            .entry(key.clone())
            .and_modify(|config| config.credentials = Some(credentials.clone()))
            .or_insert_with(|| MinioConfig {
                region: "us-east-1".to_string(),
                credentials: Some(credentials),
            });
        CLIENTS.remove(&format!("minio:{key}"));
    }

    /// Clears stored credentials for a MinIO `endpoint` while keeping it registered.
    #[cfg(feature = "minio")]
    pub(crate) fn clear_minio_credentials(endpoint: &str) {
        let Some(key) = Self::normalize_minio_endpoint(endpoint) else {
            return;
        };
        if let Some(mut config) = MINIO_ENDPOINTS.get_mut(&key) {
            config.credentials = None;
        }
        CLIENTS.remove(&format!("minio:{key}"));
    }

    /// Sets the signing `region` of a MinIO `endpoint`, registering it if needed.
    #[cfg(feature = "minio")]
    pub(crate) fn set_minio_region(endpoint: &str, region: &str) {
        let Some(key) = Self::normalize_minio_endpoint(endpoint) else {
            return;
        };
        let region: String = region.to_ascii_lowercase();
        MINIO_ENDPOINTS
            .entry(key.clone())
            .and_modify(|config| config.region.clone_from(&region))
            .or_insert_with(|| MinioConfig {
                region,
                credentials: None,
            });
        CLIENTS.remove(&format!("minio:{key}"));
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
            #[cfg(feature = "minio")]
            Self::Minio { endpoint } => MINIO_ENDPOINTS
                .get(&endpoint.to_ascii_lowercase())
                .and_then(|entry| entry.credentials.clone()),
        }
    }
}

impl S3Service<'_> {
    //! Client

    /// Gets the client for the service.
    ///
    /// # Note
    /// - A client is made again once its credentials or region change.
    pub(in crate::system::s3) async fn client(self) -> Client {
        let key: String = self.key();
        let credentials: Option<Credentials> = self.credentials();
        let region: String = self.region();
        if let Some(entry) = CLIENTS.get(&key) {
            let cached: &CachedClient = entry.value();
            if cached.credentials == credentials && cached.region == region {
                return cached.client.clone();
            }
        }
        let client: Client = self.create_client(credentials.clone(), &region).await;
        if self.credentials() == credentials && self.region() == region {
            CLIENTS.insert(
                key,
                CachedClient {
                    credentials,
                    region,
                    client: client.clone(),
                },
            );
        }
        client
    }

    /// Creates a client for the service.
    ///
    /// # Note
    /// - The region is passed to `aws_config::defaults` so it does not probe EC2 IMDS.
    /// - AWS S3 clears any inherited `AWS_ENDPOINT_URL` so requests reach AWS S3.
    /// - MinIO enables path-style addressing so custom hosts work without subdomain DNS.
    /// - Without `credentials` it loads the default AWS credentials.
    async fn create_client(self, credentials: Option<Credentials>, region: &str) -> Client {
        let mut loader =
            aws_config::defaults(BehaviorVersion::latest()).region(Region::new(region.to_string()));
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
            #[cfg(feature = "minio")]
            Self::Minio { endpoint } => {
                builder.set_endpoint_url(Some(endpoint.to_ascii_lowercase()));
                builder.set_force_path_style(Some(true));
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

    #[cfg(feature = "minio")]
    #[test]
    fn minio_endpoints_credentials_and_region() {
        let endpoint: &str = "http://minio-service-test.local:9000";
        S3Service::set_minio_credentials(
            "http://MINIO-SERVICE-TEST.LOCAL:9000/",
            "minioadmin",
            "secret",
            Some("tok"),
        );
        assert!(S3Service::is_minio_endpoint(endpoint));
        let service: S3Service = S3Service::Minio { endpoint };
        assert_eq!(service.region(), "us-east-1");
        let creds = service.credentials().unwrap();
        assert_eq!(creds.access_key_id(), "minioadmin");
        assert_eq!(creds.session_token(), Some("tok"));

        S3Service::set_minio_region(endpoint, "EU-WEST-1");
        assert_eq!(service.region(), "eu-west-1");
        assert!(service.credentials().is_some());

        S3Service::clear_minio_credentials(endpoint);
        assert!(S3Service::is_minio_endpoint(endpoint));
        assert!(service.credentials().is_none());

        S3Service::unregister_minio_endpoint(endpoint);
        assert!(!S3Service::is_minio_endpoint(endpoint));
    }
}

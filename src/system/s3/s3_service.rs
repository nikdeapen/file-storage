use aws_config::{BehaviorVersion, Region, SdkConfig};
use aws_sdk_s3::config::{Builder, Credentials};
use aws_sdk_s3::Client;
use dashmap::DashMap;
use std::sync::LazyLock;

#[cfg(not(any(feature = "r2", feature = "s3")))]
compile_error!("The s3-api feature only holds the shared code. Enable r2 or s3 instead.");

/// The credentials set for each Cloudflare R2 account. `(account_id -> credentials)`.
#[cfg(feature = "r2")]
static R2_CREDENTIALS: LazyLock<DashMap<String, Credentials>> = LazyLock::new(DashMap::new);

/// The global `Client` map. `(service key -> (credentials, client))`.
///
/// # Note
/// - The key is the R2 endpoint or the AWS region. They cannot collide.
/// - The credentials are the ones set for the service when the client was made.
/// - They are `None` for a client with the default AWS credentials.
static CLIENTS: LazyLock<DashMap<String, (Option<Credentials>, Client)>> =
    LazyLock::new(DashMap::new);

/// The service that holds an S3 path.
#[derive(Copy, Clone, Ord, PartialOrd, Eq, PartialEq, Hash, Debug)]
pub(crate) enum S3Service<'a> {
    /// A Cloudflare R2 account, at an `endpoint` like `https://{account}.r2.cloudflarestorage.com`.
    #[cfg(feature = "r2")]
    R2 { endpoint: &'a str },

    /// An AWS S3 `region`, like `us-east-1`.
    #[cfg(feature = "s3")]
    Aws { region: &'a str },
}

impl<'a> S3Service<'a> {
    //! Properties

    /// Gets the key of the service's client. It is the R2 endpoint or the AWS region.
    fn key(self) -> &'a str {
        match self {
            #[cfg(feature = "r2")]
            Self::R2 { endpoint } => endpoint,
            #[cfg(feature = "s3")]
            Self::Aws { region } => region,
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
    ) {
        let credentials: Credentials =
            Credentials::new(access_key_id, secret_access_key, None, None, "file-storage");
        R2_CREDENTIALS.insert(account_id.to_string(), credentials);
    }

    /// Gets the credentials set for the service.
    ///
    /// # Note
    /// - It is `None` for the default AWS credentials. AWS S3 always uses them.
    fn credentials(self) -> Option<Credentials> {
        match self {
            #[cfg(feature = "r2")]
            Self::R2 { endpoint } => {
                let host: &str = endpoint.strip_prefix("https://")?;
                let account_id: &str = host.split_once('.')?.0;
                R2_CREDENTIALS
                    .get(account_id)
                    .map(|entry| entry.value().clone())
            }
            #[cfg(feature = "s3")]
            Self::Aws { .. } => None,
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
        let credentials: Option<Credentials> = self.credentials();
        if let Some(entry) = CLIENTS.get(self.key()) {
            let (client_credentials, client) = entry.value();
            if *client_credentials == credentials {
                return client.clone();
            }
        }
        let client: Client = self.create_client(credentials.clone()).await;
        CLIENTS.insert(self.key().to_string(), (credentials, client.clone()));
        client
    }

    /// Creates a client for the service.
    ///
    /// # Note
    /// - Without `credentials` it loads the default AWS credentials.
    async fn create_client(self, credentials: Option<Credentials>) -> Client {
        let defaults: SdkConfig = aws_config::load_defaults(BehaviorVersion::latest()).await;
        let mut builder: Builder = match self {
            #[cfg(feature = "r2")]
            Self::R2 { endpoint } => Builder::from(&defaults)
                .endpoint_url(endpoint)
                .region(Region::new("auto")),
            #[cfg(feature = "s3")]
            Self::Aws { region } => {
                Builder::from(&defaults).region(Region::new(region.to_string()))
            }
        };
        if let Some(credentials) = credentials {
            builder = builder.credentials_provider(credentials);
        }
        Client::from_conf(builder.build())
    }
}

#[cfg(all(test, feature = "r2"))]
mod tests {
    use super::S3Service;

    #[test]
    fn credentials() {
        S3Service::set_r2_credentials("credentialstest", "key", "secret");
        let test_cases: [(&str, bool); 3] = [
            ("https://credentialstest.r2.cloudflarestorage.com", true),
            ("https://credentialstest.eu.r2.cloudflarestorage.com", true),
            ("https://other.r2.cloudflarestorage.com", false),
        ];
        for (endpoint, expected) in test_cases {
            let service: S3Service = S3Service::R2 { endpoint };
            assert_eq!(service.credentials().is_some(), expected, "{endpoint}");
        }
    }
}

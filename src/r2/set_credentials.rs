use crate::R2Path;

/// Sets the credentials of the Cloudflare R2 `account_id`.
///
/// # Note
/// - They are the S3 keys of an R2 API token.
/// - An account without them uses the default AWS credentials, such as `AWS_ACCESS_KEY_ID`.
/// - Setting them again replaces them for the requests that follow.
pub fn set_credentials(account_id: &str, access_key_id: &str, secret_access_key: &str) {
    R2Path::set_credentials(account_id, access_key_id, secret_access_key);
}

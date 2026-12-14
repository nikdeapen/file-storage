use crate::system::S3Service;

/// Sets the credentials of the Cloudflare R2 `account_id`.
///
/// # Note
/// - They are the S3 keys of an R2 API token.
/// - An account without them uses the default AWS credentials, such as `AWS_ACCESS_KEY_ID`.
/// - Setting them again replaces them for the requests that follow.
pub fn set_credentials(account_id: &str, access_key_id: &str, secret_access_key: &str) {
    S3Service::set_r2_credentials(account_id, access_key_id, secret_access_key, None);
}

/// Sets temporary credentials with a `session_token` for the Cloudflare R2 `account_id`.
///
/// # Note
/// - Setting them again replaces them for the requests that follow.
pub fn set_session_credentials(
    account_id: &str,
    access_key_id: &str,
    secret_access_key: &str,
    session_token: &str,
) {
    S3Service::set_r2_credentials(
        account_id,
        access_key_id,
        secret_access_key,
        Some(session_token),
    );
}

/// Clears the credentials stored for the Cloudflare R2 `account_id`.
///
/// # Note
/// - Later requests for the account use the default AWS credentials.
pub fn clear_credentials(account_id: &str) {
    S3Service::clear_r2_credentials(account_id);
}

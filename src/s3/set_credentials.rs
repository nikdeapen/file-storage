use crate::system::S3Service;

/// Sets the credentials of the AWS S3 `region`.
///
/// # Note
/// - A region without them uses the default AWS credentials, such as `AWS_ACCESS_KEY_ID`.
/// - Setting them again replaces them for the requests that follow.
pub fn set_credentials(region: &str, access_key_id: &str, secret_access_key: &str) {
    S3Service::set_aws_credentials(region, access_key_id, secret_access_key, None);
}

/// Sets temporary credentials with a `session_token` for the AWS S3 `region`.
///
/// # Note
/// - Setting them again replaces them for the requests that follow.
pub fn set_session_credentials(
    region: &str,
    access_key_id: &str,
    secret_access_key: &str,
    session_token: &str,
) {
    S3Service::set_aws_credentials(
        region,
        access_key_id,
        secret_access_key,
        Some(session_token),
    );
}

/// Clears the credentials stored for the AWS S3 `region`.
///
/// # Note
/// - Later requests for the region use the default AWS credentials.
pub fn clear_credentials(region: &str) {
    S3Service::clear_aws_credentials(region);
}

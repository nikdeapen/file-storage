use crate::system::S3Service;

/// Registers a MinIO `endpoint`, such as `http://localhost:9000` or `https://minio.example.com`.
///
/// # Note
/// - Only registered endpoints parse as MinIO paths in `StoragePath::parse`.
/// - An endpoint without explicit credentials uses the default AWS credentials.
/// - The default signing region is `us-east-1`. See `set_region`.
pub fn register_endpoint(endpoint: &str) {
    S3Service::register_minio_endpoint(endpoint);
}

/// Unregisters the MinIO `endpoint` and clears its stored credentials and region.
pub fn unregister_endpoint(endpoint: &str) {
    S3Service::unregister_minio_endpoint(endpoint);
}

/// Sets the credentials of the MinIO `endpoint`.
///
/// # Note
/// - Registers the `endpoint` if it is not registered yet.
/// - Setting credentials again replaces them for the requests that follow.
pub fn set_credentials(endpoint: &str, access_key_id: &str, secret_access_key: &str) {
    S3Service::set_minio_credentials(endpoint, access_key_id, secret_access_key, None);
}

/// Sets temporary credentials with a `session_token` for the MinIO `endpoint`.
///
/// # Note
/// - Registers the `endpoint` if it is not registered yet.
/// - Setting credentials again replaces them for the requests that follow.
pub fn set_session_credentials(
    endpoint: &str,
    access_key_id: &str,
    secret_access_key: &str,
    session_token: &str,
) {
    S3Service::set_minio_credentials(
        endpoint,
        access_key_id,
        secret_access_key,
        Some(session_token),
    );
}

/// Clears the credentials stored for the MinIO `endpoint`.
///
/// # Note
/// - Keeps the `endpoint` registered. Later requests use the default AWS credentials.
pub fn clear_credentials(endpoint: &str) {
    S3Service::clear_minio_credentials(endpoint);
}

/// Sets the signing `region` of the MinIO `endpoint`.
///
/// # Note
/// - Registers the `endpoint` if it is not registered yet.
/// - The default region is `us-east-1`.
pub fn set_region(endpoint: &str, region: &str) {
    S3Service::set_minio_region(endpoint, region);
}

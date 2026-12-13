# Future

## Backends

- Add async versions of all the operations.
- Add Google Cloud Storage support.
- Add Oracle Cloud Object Storage support.
- Add Azure Blob Storage support.
- Add an in-memory file system for testing.
- Add SFTP support.
- Add custom backends.
- Add custom S3-compatible endpoints, such as MinIO or Backblaze B2.
- Add per-account or per-region credentials and session token support for AWS S3 and Cloudflare R2.
- Add `r2::clear_credentials` to remove stored R2 credentials.
- Add multipart server-side copy for S3 objects over 5 GiB.
- Add cross-region server-side copy for AWS S3.
- Add multipart fallback for one-shot S3 writes over 5 GiB.

## Operations

- Add filtered listing by a glob pattern.
- Add appending to a file.
- Add `copy_to_if_not_exists`, `move_to_if_not_exists` and overwriting copy or move variants.

## Path

- Add a safe `StoragePath::new` that validates the path.
- Add path joining, like `folder.join("sub/file.txt")`.
- Add path segment iteration.
- Add normalizing the `.` and `..` segments.

## Quality

- Add typed error variants.
- Add optional `tracing` support.
- Add configurable retries for transient failures.
- Add client config, such as timeouts and concurrency limits.
- Add `no_std` support for the path module.
- Add fuzz tests for path parsing.
- Add read and write throughput benchmarks for each backend.
- Add the AWS S3 tests to CI with a test bucket.

## Ecosystem

- Add `serde` support for the path types.
- Add the `AsyncRead` and `AsyncWrite` traits for the streaming operations.
- Add a CLI tool that uses the library.

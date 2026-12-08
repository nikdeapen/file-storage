# Future

## Backends

- Add async versions of all the operations.
- Add native AWS S3 support.
- Add Google Cloud Storage support.
- Add Azure Blob Storage support.
- Add an in-memory file system for testing.
- Add SFTP support.
- Add custom backends.

## Operations

- Add `copy_to` to copy a file across backends.
- Add `move_to` to move or rename a file.
- Add file metadata, such as the size, last modified time and content type.
- Add folder creation.
- Add folder listing.
- Add `exists` for folders.
- Add filtered listing by prefix or glob pattern.
- Add appending to a file.
- Add reading a byte range.

## Path

- Add a safe `StoragePath::new` that validates the path.
- Add a borrowing `to_path` to `FilePath` and `FolderPath`.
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
- Implement `Debug` as `Display` for the path types.

## Ecosystem

- Add `serde` support for the path types.
- Add the `AsyncRead` and `AsyncWrite` traits for the streaming operations.
- Add a CLI tool that uses the library.

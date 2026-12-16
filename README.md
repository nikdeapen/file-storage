# file-storage

This library aids in accessing file-like storage.

## Features and Dependencies

```text
file-storage = "0.12.0"
```

### Primary Features

```text
memory      # enables the in-memory file system for testing (no extra dependencies)
minio       # enables MinIO storage via the AWS SDK (uses tokio)
r2          # enables Cloudflare R2 storage via the AWS SDK (uses tokio)
s3          # enables AWS S3 storage via the AWS SDK (uses tokio)
serde       # enables serde Serialize and Deserialize for path types
```

### Dependencies

Without features, the dependencies are `uuid` and, on Unix, `libc`. `uuid` makes the random names of
temp paths. `libc` gives the rename that `move_to` needs.

## Paths

Paths are parsed with `StoragePath::parse(path)`. The path format determines the file system.

- A path starting with `/` is a local Unix path.
- A path starting with a drive like `C:\`, or a UNC path like `\\server\share\`, is a local Windows
  path. So are verbatim and device paths like `\\?\C:\` and `\\?\UNC\server\share\`. A bare
  device like `\\.\COM1` is not a folder, so it fails with `InvalidInput`.
- A URL like `https://{account_id}.r2.cloudflarestorage.com/{bucket}/` is a Cloudflare R2 path. It
  needs the `r2` feature. A jurisdiction goes after the account id, like
  `https://{account_id}.eu.r2.cloudflarestorage.com/{bucket}/`.
- A URL like `https://{bucket}.s3.{region}.amazonaws.com/` is an AWS S3 path. It needs the `s3`
  feature.
- A URL like `http://localhost:9000/{bucket}/` or `https://{host}/{bucket}/` on a registered
  endpoint is a MinIO path. It needs the `minio` feature.
- A URL like `memory://{store}/` is an in-memory path. It needs the `memory` feature.

Cloudflare R2, AWS S3 and MinIO paths are S3 paths. The rest of this page says S3 for all of them.

A UNC share, an S3 bucket or an in-memory store written without its last separator gets one.
`\\server\share` parses as `\\server\share\`. An incomplete or invalid Windows path fails with
`InvalidInput`. So does an invalid URL for R2, AWS S3 or the in-memory file system, with its
feature. Any other path fails with `Unsupported`.

Local paths only work on a matching host. A Windows path on Unix fails with `UnknownFileSystem`, as
does a Unix path on Windows.

A `StoragePath` is split into a base path and a relative path. The base path is the root of the
file system, such as `/`, `C:\` or `https://account.r2.cloudflarestorage.com/bucket/`. A path is a
`FolderPath` if it equals its base path or ends with the file separator. Otherwise it is a
`FilePath`.

Windows paths always use `\` as the file separator. Parsing and appending turn each `/` into `\`.
A path built by appending equals the same path parsed in one piece. Unix and S3 paths keep `\` as
is.

Paths compare by their exact text. Letter case matters on Windows too.

`FilePath::temp()` and `FolderPath::temp()` give a random path in the system's temp folder. Nothing
is created on disk. `FolderPath::current_working_directory()` gives the working directory.

Paths support `join`, `segments`, `normalize` and `parent`. With the `serde` feature, `StoragePath`,
`FilePath` and `FolderPath` implement `Serialize` and `Deserialize`.

## Operations

Operations are called directly on the path. They dispatch to the right backend. No file system
object or client needs to be created or managed.

`FilePath` supports these operations.

- `exists`
- `metadata`
- `read`, `read_range`, `read_as_string`, `read_to_string`, `read_as_vec` and `read_to_vec`
- `write`, `write_data`, `write_empty` and `write_with_headers`
- `overwrite`, `overwrite_data`, `overwrite_with_headers`, `overwrite_if_unchanged` and
  `overwrite_with_headers_if_unchanged`
- `read_if_changed`, `read_if_unchanged` and `read_range_if_unchanged`
- `copy_to`, `copy_to_if_not_exists` and `copy_to_overwrite`
- `move_to`, `move_to_if_not_exists`, `move_to_overwrite`, `move_to_non_atomic`,
  `move_to_non_atomic_if_not_exists` and `move_to_non_atomic_overwrite`
- `delete`
- `presign_read`

`FolderPath` supports `list`, `list_with_prefix`, `list_with_glob`, `list_files`,
`list_files_with_prefix`, `list_files_with_glob` and `delete_files`. `list` lists the files and
folders directly in the folder. The other two cover every file beneath it. On S3 a folder is only
the shared start of some keys, so it exists while a key is under it.

`list_files_with_prefix` lists only the files whose paths after the folder start with a prefix, such
as `logs/2026-`. `list_with_glob` and `list_files_with_glob` filter with glob patterns (`*`, `**`,
`?`, `[a-z]`, `[!a-z]`) using `/` separators on all platforms, pushing any literal prefix down to
the backend. S3 filters the keys itself, so only the matching files are sent.

Most file operations also have an `_if_exists` or `_if_not_exists` form. These are atomic. A
backend that cannot do one atomically returns `UnsupportedOperation`. S3 cannot delete atomically.
Its `delete_if_exists` is unsupported.

`read_range` reads the bytes in a range, such as `100..` to resume a download. The range stops at
the end of the file. Its `ReadOp::version` is the file's version, so each range can be checked.

`presign_read` creates a URL that reads an S3 file without credentials until it expires. S3 limits
the expiry to 7 days. Only S3 files can be presigned. Other files fail with `UnsupportedOperation`.

`write` opens a `WriteOp` to stream a new file. The file only appears when `close` succeeds.
Dropping the `WriteOp` without calling `close` discards the write. If another writer creates the
file first, `close` fails with `FileAlreadyExists`.

`write_with_headers` and `overwrite_with_headers` take `Headers`, such as `Content-Type`. S3 stores
them with the object. The local file system ignores them. A streaming write takes them
with `WriteOp::set_headers`, and `copy_to` copies them.

`metadata` gets a file's size, last-modified time, headers and version. Local files have no headers
or versions.

`overwrite_with_headers_if_unchanged` overwrites a file only if it is still at a version. The check
and the write are one atomic step on S3. It returns the new version for the next one. Get
the version from `ReadOp::version`, so it is the version of the data that was read. Local files fail
with `UnsupportedOperation`.

`read_if_changed` reads a file only if it is no longer at a version, so polling it is cheap.
`read_range_if_unchanged` reads a range only if the file is still at a version, so every range of a
file can come from one version. Both are one atomic request on S3. Local files fail with
`UnsupportedOperation`.

`copy_to` creates its target like `write` does. `copy_to_if_not_exists` returns `Ok(false)` when the
target exists, and `copy_to_overwrite` replaces an existing target. Within one Cloudflare R2 account
and jurisdiction, or within AWS S3 (including across regions with the same credentials), S3 copies
the data itself, using multipart copies for objects over 5 GiB. Any other copy streams the data
through the process.

`move_to` is atomic. It moves a file within one local file system or one in-memory store and fails
with `UnsupportedOperation` anywhere else. `move_to_if_not_exists` returns `Ok(false)` when the
target exists, and `move_to_overwrite` atomically replaces an existing target. The
`move_to_non_atomic*` variants copy and then delete where a single rename is not possible.

## Errors

Every operation returns an `Error`. It holds the path, the `Operation`, a `Reason` and sometimes an
IO source. It converts into an `io::Error` with a matching `ErrorKind`.

`Display` shows the IO source. `source()` skips it and returns the IO source's own source. An error
chain prints the IO source once. Use `io_source` to get it.

## Local File Systems

Local symlinks are followed when checking, reading, listing and creating files. A link back to a
folder being listed is skipped. Deletes remove the link itself and never touch its target.

A local folder at a file path is not a file. `exists` returns false, reads find no file, deletes
leave it untouched and writes fail. Entries that are neither files nor folders, such as sockets, are
skipped by listing and deleting.

A local write goes to a hidden temp file in the same folder until `close` moves it into place. A
create-only write links it to the file. The link fails if the file exists. An overwrite renames it
over the file. Readers never see part of a file. A crash can leave a temp file behind, named
`.file-storage-{uuid}.tmp`. Creating a file needs hard links. File systems without them, such as
FAT, cannot create files.

An overwrite makes a new file. It has default permissions. Hard links to the old file keep the old
data.

## S3

S3 operations block on an internal tokio runtime. Calling one from inside an async runtime panics.

A missing bucket is an error. `exists`, `metadata` and opening a streaming `write` are exceptions.
They use HEAD, which cannot tell a missing bucket from a missing file. `exists` returns false,
`metadata` finds no file and `write` fails once it sends data or closes.

Keys that end with `/` are folder markers. `list_files` skips them and `delete_files` deletes them.
`list` can still show an empty subfolder for a nested folder marker. `delete_files` on a bucket's
root folder deletes every object in the bucket.

A streaming write that fits in one part uses a single upload. Larger writes send parts of 5 MiB. An
object can hold at most 10,000 parts. That is about 48.8 GiB. `WriteOp::set_size_hint` makes the
parts big enough for the expected size.

### Cloudflare R2

An account's credentials are set with `r2::set_credentials` or `r2::set_session_credentials` and
cleared with `r2::clear_credentials`. They are the S3 keys of an R2 API token. An account without
them uses the default AWS credentials, such as `AWS_ACCESS_KEY_ID` and `AWS_SECRET_ACCESS_KEY`.

### AWS S3

AWS S3 uses the default AWS credentials unless `s3::set_credentials` or `s3::set_session_credentials`
sets credentials for a region (`s3::clear_credentials` clears them). The region comes from the path.
A bucket name with a `.` is not supported, since it breaks the bucket's TLS certificate.

### MinIO

MinIO endpoints must be registered before parsing paths on them, using `minio::register_endpoint`,
`minio::set_credentials` or `minio::set_session_credentials`. `minio::set_region` sets the signing
region (default `us-east-1`), `minio::clear_credentials` clears stored credentials and
`minio::unregister_endpoint` removes the endpoint.

MinIO uses path-style addressing (`{endpoint}/{bucket}/{key}`). Overwriting copies within one MinIO
endpoint stay on the server. Create-only copies (`copy_to` and `copy_to_if_not_exists`) stream
through conditional uploads so they stay atomic across MinIO versions.

## In-Memory File System

With the `memory` feature, paths like `memory://{store}/folder/file.txt` store files in memory. Each
store name is an isolated namespace. `memory::temp_folder()` creates a root folder in a fresh random
store for tests, and `memory::clear(store)` or `memory::clear_all()` frees stored data.

The in-memory backend keeps headers and versions, supports atomic `delete_if_exists`, conditional
reads and writes, and supports atomic `move_to` within a single store.

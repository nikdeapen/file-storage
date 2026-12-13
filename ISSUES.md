# Issues

## API

- Fix `ListOp` and `ListFilesOp` losing `Sync` when the `r2` or `s3` feature is enabled.
- Rename consuming `to_path`, `to_file` and `to_folder` to `into_*` before `1.0.0`.
- Remove `unsafe` from `StoragePath::new`, `FilePath::new`, `FolderPath::new` and `truncate`, or move unchecked constructors off `new`.
- Remove `StoragePath::path_mut` so the internal `String` representation is not locked in for `1.0.0`.
- Resolve the `path()` method shadowing between `StoragePath` and `FilePath` or `FolderPath`.
- Review the split between `Error` and `io::Error` in `parse`, `temp` and `current_working_directory` before `1.0.0`.
- Review `Headers::add_header` naming, since it replaces an existing header rather than appending.
- Review `write_with_headers` and `overwrite_with_headers` naming and whether writes and `WriteOp::close` should return `FileVersion`.
- Review `WriteOp::set_headers` and `set_size_hint` silently ignoring calls made after writing data.
- Review `FilePath::delete_if_exists` deleting an empty local folder while returning `false`.
- Implement `Ord` and `PartialOrd` on `FolderEntry` by path bytes, and decide if it should be `#[non_exhaustive]`.
- Add `#[must_use]` to `WriteOp`, `ListOp` and `ListFilesOp`, and implement `FusedIterator` for `ListOp` and `ListFilesOp`.

## Path

- Fix `StoragePath::clone_with_extra_capacity` overflowing `usize` instead of using `saturating_add`.
- Fix `StoragePath::truncate` panicking in debug builds on `new_len > self.len()` while succeeding in release.
- Fix malformed Windows UNC prefix `\\\` returning `Unsupported` while `\\/` returns `InvalidInput`.
- Add `debug_assert!` checks to `FilePath::new` and `FolderPath::new`.
- Tighten S3 bucket name validation to reject names under 3 bytes, over 63 bytes or with leading or trailing hyphens.
- Return `InvalidInput` instead of `Unsupported` for R2 and AWS S3 URLs with ports or queries.

## Operations

- Fix `ByteRange::from_bounds` saturating `u64::MAX` bounds, which drops a byte on `..=u64::MAX` and makes excluded `u64::MAX` non-empty.
- Fix `copy_to` streaming fallback reporting `Read` or `Write` instead of `Copy`, and attributing target write failures to the source path.
- Fix `move_to_non_atomic` fallback reporting `Copy`, `Read`, `Write` or `Delete` instead of `Move`.
- Avoid allocating a `String` per header in `Headers::hash`.

## Local

- Call `SYS_renameat2` via `libc::syscall` on Linux so `move_to` links on musl and older glibc.
- Handle Windows `ERROR_DIRECTORY` in `is_not_found` so listing or deleting under a file matches Unix.
- Fix symlink loop detection in `LocalListFilesOp` re-entering an ancestor folder reached through a symlink.
- Close the open temp `File` handle before publishing or unlinking in `LocalWriteOp` and its `Drop`.
- Replace recursive directory traversal in `delete_files` with an explicit stack to avoid `EMFILE` and stack overflow.
- Check `ENOTEMPTY` or `ERROR_DIR_NOT_EMPTY` directly in `remove_emptied_dir` instead of a racy `read_dir` probe.
- Fix `delete_if_exists` failing on concurrent deletion of a Windows folder link or a concurrently removed directory.
- Fix `read_range` failing with `EINVAL` on offsets above `i64::MAX` instead of returning an empty read.
- Fix `move_to` creating empty target parent folders before checking if the rename succeeds or is supported.
- Fix `move_to` misclassifying an existing directory or broken symlink at the target as `FileAlreadyExists`.
- Fix `write` and `overwrite` treating special files like FIFOs as existing files or silently replacing them.
- Use random temp file names in `LocalPath::create_temp` so crashed PID 1 containers cannot exhaust the 100 attempts.
- Check `may_match` before `stat` in `LocalListFilesOp` so unrelated unreadable entries do not fail a prefixed listing.

## S3

- Pass the known region into `aws_config::defaults` so client creation does not probe EC2 IMDS.
- Clear any inherited `AWS_ENDPOINT_URL` on AWS S3 clients so requests do not silently hit the wrong host.
- Normalize R2 account ids and endpoints to ASCII lowercase so credential lookup, caching and server-side copies ignore host case.
- Fix the concurrent `S3Service::client` race that can overwrite newer credentials with an older client.
- Prevent custom `x-amz-meta-*` metadata from overwriting standard HTTP headers in `S3Headers::to_headers`.
- Handle AWS S3 `ConditionalRequestConflict` on concurrent conditional writes, completions and copies.
- Replace hardcoded `"R2"` strings in shared S3 error messages and comments with `"S3"`.
- Use a single `PutObject` in `S3WriteOp::close` when a small write fits in one part instead of a 3-request multipart upload.
- Fix `FolderPath::list` yielding empty folders for S3 folder marker objects via `common_prefixes`.
- Verify `read_range` on 0-byte S3 files and `read_range_if_unchanged` when a range is out of bounds on a changed file.
- Verify `file.copy_to(&file)` on AWS S3 returns `FileAlreadyExists` rather than `InvalidRequest`.
- Chunk `delete_files` batches explicitly at 1000 keys instead of assuming `ListObjectsV2` page sizes.
- Fix the 32-bit test panic in `S3WriteOp::size_hint_sets_the_part_size` for the 5 GiB clamp.

## Docs

- Fix `README.md` saying only `exists` cannot tell a missing S3 bucket from a missing file, since `metadata` and `write` also use `HEAD`.
- Document the 5 GiB single-request limit and R2 jurisdiction match for server-side `copy_to` in `README.md` and rustdoc.
- Mention AWS S3 invalid URLs in `StoragePath::parse` error docs.
- Document symlink behavior for `move_to` on broken or folder symlinks and `move_to_non_atomic` dereferencing on fallback.
- Document `ReadOp::version` returning `None` for ranged reads on 0-byte S3 files and `WriteOp::write` short writes on local files.
- Update the commit tag list in `CONTRIBUTING.md` to include the tags currently in use.

## Testing

- Add unit tests for S3 `copy_error`, `check_deleted`, `page_entries`, `S3ReadOp` and `get_error`.
- Gate shared S3 unit tests on both `r2` and `s3` instead of only `r2` so they run under `--features s3`.
- Add cloud integration tests for 0-byte `read_range`, folder marker objects, multi-page listing, aborted multipart uploads and missing S3 buckets.

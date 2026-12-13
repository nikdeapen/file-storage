# Issues

## Docs

- Fix `README.md` saying only `exists` cannot tell a missing S3 bucket from a missing file, since `metadata` and `write` also use `HEAD`.
- Document the 5 GiB single-request limit and R2 jurisdiction match for server-side `copy_to` in `README.md` and rustdoc.
- Mention AWS S3 invalid URLs in `StoragePath::parse` error docs.
- Document symlink behavior for `move_to` on broken or folder symlinks and `move_to_non_atomic` dereferencing on fallback.
- Document `ReadOp::version` returning `None` for ranged reads on 0-byte S3 files and `WriteOp::write` short writes on local files.
- Update the commit tag list in `CONTRIBUTING.md` to include the tags currently in use.

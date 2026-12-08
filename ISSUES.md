# Issues

## Cloudflare R2

- Load per-account credentials, since every account's client loads the default AWS credentials.
- Raise the ~48.8 GiB cap of a streaming write with a size hint or bigger parts.
- Accept the jurisdiction endpoints like `{account}.eu.r2.cloudflarestorage.com`, which `parse` rejects.

## Path

- Accept the Windows verbatim and device paths like `\\?\C:\` and `\\.\COM1`, which `parse` rejects.

## Testing

- Run the ignored R2 tests in CI with credentials.
- Add a Windows CI job, since the Windows-only code is never compiled.

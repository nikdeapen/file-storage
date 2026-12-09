# Issues

## Cloudflare R2

- Raise the ~48.8 GiB cap of a streaming write with a size hint or bigger parts.

## Path

- Accept the Windows verbatim and device paths like `\\?\C:\` and `\\.\COM1`, which `parse` rejects.

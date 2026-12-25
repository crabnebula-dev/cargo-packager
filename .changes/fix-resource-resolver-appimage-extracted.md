---
"cargo-packager-resource-resolver": patch
"@crabnebula/packager-resource-resolver": patch
---

Fixed `resources_dir` returning an `InvalidAppImage` error for an AppImage that runs without FUSE (`--appimage-extract-and-run` or `APPIMAGE_EXTRACT_AND_RUN`), or when `TMPDIR` is a symlink or ends with a slash.

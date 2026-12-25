---
"cargo-packager": patch
"@crabnebula/packager": patch
---

Fixed packaging an AppImage when the main binary name contains spaces and its path is relative. The path is now resolved from `binaries-dir` or `out-dir`, like in the other formats.

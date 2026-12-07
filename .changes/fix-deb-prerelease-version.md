---
"cargo-packager": patch
"@crabnebula/packager": patch
---

Use `~` for pre-releases in the `.deb` control file `Version` field (`1.0.0-beta.1` becomes `1.0.0~beta.1`), so that dpkg sorts them before the final release.

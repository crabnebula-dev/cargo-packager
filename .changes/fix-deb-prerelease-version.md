---
"cargo-packager": patch
"@crabnebula/packager": patch
---

Use `~` for pre-releases in the `.deb` control file `Version` field (`1.0.0-beta.1` becomes `1.0.0~beta.1`), so that dpkg sorts them before the final release. Hyphens inside the pre-release and build metadata are written as dots (`1.0.0-rc-1+build-5` becomes `1.0.0~rc.1+build.5`). A version that is not semver is left unchanged.

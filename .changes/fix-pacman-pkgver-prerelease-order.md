---
"cargo-packager": patch
"@crabnebula/packager": patch
---

Fixed pre-release versions sorting after the final release in the generated pacman `PKGBUILD`. A version such as `1.0.0-beta.1` is now written as `pkgver=1.0.0beta.1` instead of `pkgver=1.0.0_beta.1`.

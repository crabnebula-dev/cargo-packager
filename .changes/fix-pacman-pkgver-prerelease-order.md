---
"cargo-packager": patch
"@crabnebula/packager": patch
---

Fixed the `pkgver` of pre-release versions in the generated pacman `PKGBUILD`. It contained hyphens, which `makepkg` rejects. A version such as `1.0.0-beta.1` is now written as `1.0.0beta.1`, which pacman sorts before the final release. Numeric pre-releases such as `1.0.0-1` are written as `1.0.0_1`, which still sorts after it.

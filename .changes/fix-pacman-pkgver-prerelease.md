---
"cargo-packager": patch
"@crabnebula/packager": patch
---

Fixed the generated pacman `PKGBUILD` using a `pkgver` containing hyphens for prerelease versions (e.g. `1.0.0-beta.1`), which `makepkg` rejects. Hyphens are now replaced with underscores.

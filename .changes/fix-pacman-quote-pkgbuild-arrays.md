---
"cargo-packager": patch
"@crabnebula/packager": patch
---

Quote `depends`, `provides`, `conflicts`, and `replaces` array entries in generated pacman `PKGBUILD` files so version constraints such as `glibc>=2.38` do not cause bash syntax errors.

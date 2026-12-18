---
"cargo-packager": minor
"@crabnebula/packager": minor
---

**Breaking:** Fixed the generated `PKGBUILD` installing a link to the source archive into the root directory of the pacman package by staging the payload under `data/` inside the `.tar.gz` archive and copying only `${srcdir}/data/.` in `package()`. Custom `pacman.source` archives must now place their payload files under `data/`.

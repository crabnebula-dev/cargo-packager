---
"cargo-packager": patch
"@crabnebula/packager": patch
---

The CLI now warns with the file path and parse error when a discovered Packager.toml or packager.json is invalid, instead of ignoring it. Packaging still continues, so an unrelated file matched by the search is not fatal.

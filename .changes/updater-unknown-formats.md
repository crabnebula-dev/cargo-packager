---
"cargo-packager-updater": patch
"@crabnebula/updater": patch
---

Ignore platforms with an unknown format in the update endpoint response instead of rejecting the whole response, and try the next endpoint when one has a new release without a package for the current target.

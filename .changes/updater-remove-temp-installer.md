---
"cargo-packager-updater": patch
"@crabnebula/updater": patch
---

On Windows, delete the NSIS or MSI installer written to the temp directory once it exits, whether or not the update succeeded.

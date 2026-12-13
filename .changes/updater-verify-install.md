---
"cargo-packager-updater": minor
"@crabnebula/updater": minor
---

Rust `Update::install` and Node.js `update.install(buffer)` verify the supplied bytes and signed version before invoking the platform installer. Combined download and install calls verify the package once. Rust callers can use `Update::verify` for cached packages and `verify_signature` for detached signatures over custom manifests.

---
"cargo-packager-updater": minor
---

`Update::install` verifies the supplied bytes and signed version before invoking the platform installer. Rust callers can use `Update::verify` for cached packages and `verify_signature` for detached signatures over custom manifests.

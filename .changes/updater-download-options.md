---
"cargo-packager-updater": minor
---

Rust callers can use `Update::download_with_options` to limit package size, set a connection timeout, reject redirects and cancel between chunks. Existing download methods keep their defaults.

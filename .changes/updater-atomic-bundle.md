---
"cargo-packager-updater": minor
---

On macOS, stage one application bundle beside the installed app and atomically exchange them. Rust callers can use `Update::install_with_bundle_check` to limit unpacked bytes and validate the candidate before the exchange.

**Breaking:** when the destination directory is not writable the updater returns an error. Applications should offer manual installation to users who previously relied on the administrator prompt.

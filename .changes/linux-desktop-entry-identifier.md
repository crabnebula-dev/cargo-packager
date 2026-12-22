---
"cargo-packager": patch
"@crabnebula/packager": patch
---

Added a Linux `desktopFileName` setting to override desktop entry and icon file names. If unset, the application identifier is used, falling back to the main binary name when no identifier is configured. Names must contain only ASCII letters, digits, `.`, `_`, or `-`.

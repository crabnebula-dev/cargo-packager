---
"cargo-packager": patch
"@crabnebula/packager": patch
---

Fixed the WiX backend treating `.rtf` license files as plain text and wrapping them in another RTF document. They are now used as is.

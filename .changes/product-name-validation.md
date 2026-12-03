---
"cargo-packager": minor
"@crabnebula/packager": minor
---

Packaging now fails early when the product name contains any of the characters `/ \ : * ? " < > |`, since the product name is used in file names.

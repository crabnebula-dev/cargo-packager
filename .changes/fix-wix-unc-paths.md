---
"cargo-packager": patch
"@crabnebula/packager": patch
---

Fixed the WiX backend failing with custom WiX fragments on Windows because `candle.exe` can't handle paths with `\\?\` UNC prefix. The prefix is now stripped where possible.

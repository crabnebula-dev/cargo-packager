---
"cargo-packager": patch
"@crabnebula/packager": patch
---

Fixed NSIS reinstall followed by uninstall leaving the file extension default pointing at a deleted ProgID: the file association macros no longer back up or restore their own class, and uninstall removes the stale `_backup` value.

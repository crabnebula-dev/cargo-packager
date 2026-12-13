---
"cargo-packager-updater": minor
---

Launch NSIS installers through the Windows API without PowerShell. Pass unquoted installer arguments, including an absolute `/D=` directory. The updater places the directory last and rejects ambiguous quoting. Rust callers can use `Update::launch_nsis_at` to choose an unused executable path and coordinate shutdown after launch.

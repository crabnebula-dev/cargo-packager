---
"cargo-packager-updater": minor
"@crabnebula/updater": minor
---

Launch NSIS installers through the Windows API without PowerShell. Rust callers can use `Update::launch_nsis_at` to choose an unused executable path and coordinate shutdown after launch.

**Breaking:** pass individual NSIS arguments without quotes in Rust or Node.js. The updater quotes values for `GetOptions`, rejects embedded double quotes and control characters, and places a single absolute `/D=` directory last.

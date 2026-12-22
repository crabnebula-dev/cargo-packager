---
"cargo-packager": minor
"@crabnebula/packager": minor
---

**Breaking:** the AppImage, .deb, Pacman, NSIS and .msi output filenames change when the product name differs from the name of the main binary, for example `my-app_1.0.0_x64-setup.exe` becomes `My App_1.0.0_x64-setup.exe`. Update release scripts, download links and update manifests that reference the old filenames. Installed apps are not affected.

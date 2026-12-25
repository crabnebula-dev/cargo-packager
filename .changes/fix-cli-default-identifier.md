---
"cargo-packager": minor
"@crabnebula/packager": minor
---

**Breaking:** Fixed the default `identifier` containing characters that are not allowed when the first author in `Cargo.toml` has an email or non-ASCII letters, which made Linux packaging fail. For those authors the default identifier and publisher change, for example `com.john-doe-<john@example-com>.my-app` becomes `com.john-doe.my-app`. Set `identifier` explicitly to keep the previous value.

# Changelog

## [0.3.0]

- [`e2c8d5f`](https://www.github.com/crabnebula-dev/cargo-packager/commit/e2c8d5fb284b3eb14ccd41b6b076ca3b91f4a521) ([#531](https://www.github.com/crabnebula-dev/cargo-packager/pull/531)) Fix `dangerousInsecureTransportProtocol` only applying to `checkUpdate`: the `Update` it returns now keeps the opt-in, so `download` and `downloadAndInstall` no longer reject `http` download URLs in release builds.
- [`1416b46`](https://www.github.com/crabnebula-dev/cargo-packager/commit/1416b468555799994bc2c612035f780777ac8da9) ([#530](https://www.github.com/crabnebula-dev/cargo-packager/pull/530)) Try the next update endpoint when one responds successfully with a body that is not valid JSON, instead of failing the update check immediately.
- [`49f3ec1`](https://www.github.com/crabnebula-dev/cargo-packager/commit/49f3ec10a3e17871b92d0511b85012ff2f8e9993) ([#435](https://www.github.com/crabnebula-dev/cargo-packager/pull/435)) The updater now rejects an update whose signature does not contain a signed app version, or whose signed version does not match the version advertised by the update manifest, preventing downgrade attacks.
    
    **Breaking:** update `cargo-packager` and `cargo-packager-updater` together. Updates signed by an older `cargo-packager` or another minisign signer cannot be installed by the new updater.
- [`0a3ea3a`](https://www.github.com/crabnebula-dev/cargo-packager/commit/0a3ea3a089363b7e77dfca238be5bbcf3f4d75f6) ([#434](https://www.github.com/crabnebula-dev/cargo-packager/pull/434)) Enforce secure transport when checking for and downloading updates. Update endpoints and download URLs must now use HTTPS in release builds; no host is exempt (not even loopback addresses). Plain `http` is allowed in debug builds to ease local development, with a warning that it will be rejected in release builds unless explicitly enabled. Redirects that downgrade from `https` to `http` are refused, and the number of followed redirects is capped. Set `Config::dangerousInsecureTransportProtocol` (or `UpdaterBuilder::dangerous_insecure_transport_protocol`) to opt back into insecure transport for trusted, isolated networks. The Node.js bindings expose this as `dangerousInsecureTransportProtocol`.

### Dependencies

- Upgraded to `cargo-packager-updater@0.3.0`

## \[0.2.3]

- [`d861f1a`](https://www.github.com/crabnebula-dev/cargo-packager/commit/d861f1a6b1dfe585014e04234b33d49b1a895219) ([#356](https://www.github.com/crabnebula-dev/cargo-packager/pull/356)) Pull enhancements from tauri-plugin-updater.

### Dependencies

- Upgraded to `cargo-packager-updater@0.2.3`

## \[0.2.2]

### Dependencies

- Upgraded to `cargo-packager-updater@0.2.2`

## \[0.2.1]

### Dependencies

- Upgraded to `cargo-packager-updater@0.2.1`
- Upgraded to `cargo-packager-utils@0.1.1`

## \[0.2.0]

- [`c16d17a`](https://www.github.com/crabnebula-dev/cargo-packager/commit/c16d17ae190f49be3f9e78c5441bee16c0f8fc69) Enable `rustls-tls` feature flag by default.

### Dependencies

- Upgraded to `cargo-packager-updater@0.2.0`

## \[0.1.4]

- [`3ee2290`](https://www.github.com/crabnebula-dev/cargo-packager/commit/3ee2290df518103056b295dae426b38a65293048)([#147](https://www.github.com/crabnebula-dev/cargo-packager/pull/147)) Prevent powershell window from opening when the msi and nsis installer are executed.

### Dependencies

- Upgraded to `cargo-packager-updater@0.1.4`

## \[0.1.3]

- [`0e00ca2`](https://www.github.com/crabnebula-dev/cargo-packager/commit/0e00ca25fc0e71cad4bb7085edda067a184e5ec7)([#146](https://www.github.com/crabnebula-dev/cargo-packager/pull/146)) Enable native certificates via `rustls-native-certs`.

### Dependencies

- Upgraded to `cargo-packager-updater@0.1.3`

## \[0.1.2]

- [`005a55f`](https://www.github.com/crabnebula-dev/cargo-packager/commit/005a55fb27b92503b3d6f936cffb088ccf346c40)([#143](https://www.github.com/crabnebula-dev/cargo-packager/pull/143)) Fix the download callback parameters to be accurate to typescript definitions

### Dependencies

- Upgraded to `cargo-packager-utils@0.1.0`
- Upgraded to `cargo-packager-updater@0.1.2`

## \[0.1.1]

- [`feb53a2`](https://www.github.com/crabnebula-dev/cargo-packager/commit/feb53a2f16ef2c8d93ff2d73a4eb318490f33471)([#102](https://www.github.com/crabnebula-dev/cargo-packager/pull/102)) Fix NSIS updater failing to launch when using `basicUi` mode.

### Dependencies

- Upgraded to `cargo-packager-updater@0.1.1`

## \[0.1.0]

- [`c4fa8fd`](https://www.github.com/crabnebula-dev/cargo-packager/commit/c4fa8fd6334b7fd0c32710ea2df0b54aa6bde713) Initial release.

### Dependencies

- Upgraded to `cargo-packager-updater@0.1.0`

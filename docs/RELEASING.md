# Releasing

## Version

Set the version in `apps/desktop/src-tauri/tauri.conf.json`,
`Cargo.toml` (`[workspace.package] version`) and
`apps/desktop/package.json`, then tag: `git tag v1.2.3 && git push --tags`.

## Installers

The **Release** workflow (`.github/workflows/release.yml`) runs on version
tags and attaches installers to a GitHub release. It stays a draft until the
installers of every platform are attached, and is then published:

| Platform | Files | Notes |
|---|---|---|
| Windows 10/11 | `.exe` (NSIS, per-user, no admin rights), `.msi` | WebView2 is installed by an embedded bootstrapper when missing (needs internet once). |
| macOS 11+ | `.dmg` / `.app` for Apple silicon and Intel | |
| Linux | `.deb`, `.rpm`, `.AppImage` | Needs WebKitGTK 4.1 (pulled in by the packages). |

All installers register `.hds` project files.

Build locally on each platform:

```sh
cd apps/desktop
npm ci
npx tauri build                          # all installer types for this OS
npx tauri build --bundles app,dmg        # macOS only the app and disk image
```

Results are in `target/release/bundle/`.

**Fully offline Windows installs.** For computers that may lack WebView2
and have no internet, merge the offline configuration, which embeds the
WebView2 offline installer (about 127 MB more):

```sh
npx tauri build --config src-tauri/tauri.offline.conf.json
```

## Signing

Without certificates the builds work, but Windows SmartScreen and macOS
Gatekeeper warn before the first start (Windows: More info › Run anyway;
macOS: System Settings › Privacy & Security › Open Anyway). The Mac app has an
ad-hoc signature (`signingIdentity: "-"`), because Apple silicon does not start
downloaded apps without any. To sign properly:

- **macOS**: an Apple Developer ID certificate and notarisation. Provide
  `APPLE_CERTIFICATE` (base64 .p12), `APPLE_CERTIFICATE_PASSWORD`,
  `APPLE_SIGNING_IDENTITY`, and `APPLE_ID` / `APPLE_PASSWORD` /
  `APPLE_TEAM_ID` as repository secrets and pass them as environment
  variables to `tauri-action`.
- **Windows**: an Authenticode certificate; set
  `bundle.windows.certificateThumbprint` (or a `signCommand`) as described in
  the Tauri documentation.

## Before tagging

- CI is green on all three platforms.
- `docs/ROADMAP.md` lists what changed.
- Smoke test an installer: install, open the sample project
  (`cargo run -p hds-project --example sample_house -- sample.hds`), edit,
  save, reopen, export a PDF and a GLB.

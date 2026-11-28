# Release and Patches

Status: Draft
Last updated: 2026-11-28
Applies to: every platform
Requirement prefix: REL

## Problem

GumiCord ships native patches (the loader library, the desktop launcher, the
iOS dylib) plus plugin bundles and a `version.json` the runtime and launchers
read. Today the site workflow builds some of these for GitHub Pages, and a
separate tag workflow delegates to an external reusable workflow. There is no
single, self-contained GitHub Actions path that produces a downloadable patch
release with checksums. This spec defines one.

## Goals

- `REL-1` A GitHub Actions workflow builds every shippable artifact from a clean
  checkout on a tag or a manual dispatch.
- `REL-2` The artifacts are published as a GitHub Release with a SHA-256
  checksum file, so a user or the launcher can verify them.
- `REL-3` The build is reproducible: `--locked`, a pinned toolchain, and the
  same commands CI uses.
- `REL-4` A failed build or a missing artifact fails the release and publishes
  nothing partial.
- `REL-5` Signing keys are never printed, logged, or uploaded as artifacts.
- `REL-6` The patch release is independent of the site (Pages) deploy, so
  patches can ship before the site is ready.

## Artifacts

| Artifact | Platform | Source | Published name |
|---|---|---|---|
| Loader | Windows x86-64 | `phoenix-loader` | `phoenix-windows-x86_64.dll` |
| Launcher | Windows x86-64 | `phoenix-inject` | `gumicord-windows-x86_64.exe` |
| Loader | Linux x86-64 | `phoenix-loader` | `libphoenix-linux-x86_64.so` |
| Loader | macOS arm64 | `phoenix-loader` | `libphoenix-macos-arm64.dylib` |
| Loader | iOS arm64 | `phoenix-loader` | `libphoenix-ios.dylib` |
| Plugins | any | `web/tools/bundle-plugins.ts` | `plugins/<name>.js`, `plugins/index.json` |
| Manifest | any | `bundle-plugins.ts` | `version.json` |
| Checksums | any | `sha256sum` | `SHA256SUMS` |

The loader embeds its version as `phoenix-version:<version>;`, which
`bundle-plugins.ts` reads to write `version.json`. A desktop-only build without
the Android loader still writes `version.json` from the desktop loader's CRC set.

## Triggers

- Push of a tag matching `patch-*` (for example `patch-2026.11.28`).
- `workflow_dispatch` with an optional `tag` input, for a manual run.

The workflow never runs on every push. CI (`ci.yml`) still runs on pull requests
and the merge queue; the patch workflow is a release step, not a gate.

## Build matrix

| Job | Runner | Steps |
|---|---|---|
| windows | `windows-latest` | `cargo build --locked --release -p phoenix-loader -p phoenix-inject` with `RUSTFLAGS=-C target-feature=+crt-static` |
| linux | `ubuntu-22.04` | `cargo build --locked --release -p phoenix-loader` (older glibc for the AppImage) |
| macos | `macos-15` | `cargo build --locked --release -p phoenix-loader`, then `codesign --force --sign -` |
| ios | `macos-15` | `cargo build --locked --release --target aarch64-apple-ios -p phoenix-loader`, then `codesign` |
| plugins | `ubuntu-latest` | `node web/tools/bundle-plugins.ts` with esbuild, then collect `web/plugins` and `version.json` |
| release | `ubuntu-latest` | Download every artifact, write `SHA256SUMS`, create the GitHub Release |

`ubuntu-22.04` links the Linux loader against an older glibc than Discord's
AppImage needs, so it loads anywhere Discord runs. macOS Phoenix is arm64 only,
which `macos-15` builds natively.

## Checksums and verification

The release job writes `SHA256SUMS` over every published file. The launchers and
the runtime's update check compare against `version.json` (CRC-32 for the loader,
launcher, and plugin bundles) and the checksum file (SHA-256 for the release).
A mismatch aborts the update and keeps the installed copy.

## Signing

- Android APKs are signed with `crates/patcher/keys/`, v3 only, with the
  rotation proof. The keys are added to the runner from secrets, never committed
  and never echoed. `apksigner verify --print-certs` is the release check.
- The macOS dylib is ad-hoc signed (`codesign --sign -`) so it loads; the
  installer re-signs the Discord copy that embeds it.
- The Windows launcher is not Authenticode-signed in this pipeline; a future
  milestone can add a certificate from secrets.

## Failure and rollback

| Failure | Response |
|---|---|
| A build fails | The release job is skipped; nothing is published. |
| An artifact is missing | `if-no-files-found: error` fails the upload. |
| A checksum mismatches | The update aborts and the installed copy stays. |
| A bad release ships | Delete the tag and release; users keep the previous version because the launcher compares versions and CRCs. |

## Relationship to the site and tag workflows

- `site.yml` builds the same native artifacts and deploys them to
  `assets.gumicord.dev` through GitHub Pages. It is the site path.
- `release.yml` tags and runs the external reusable release workflow. It is the
  version-bump path.
- `patch.yml` (this spec) is the self-contained, downloadable patch release. It
  does not depend on the site or the external workflow, so a patch can ship even
  when the site is not ready (`PROD-9`, roadmap M7).

The three share the same build commands and the same `version.json` format, so
they stay consistent. A change to the artifact set updates all three.

## Security and privacy

- Secrets (signing keys, tokens) are used only on the runner and never printed
  or uploaded. The `permissions` block is least-privilege: `contents: write` only
  on the release job.
- The workflow checks out with `persist-credentials: false`.
- No user data, tokens, or private messages are part of any artifact.

See `0007-security-and-privacy.md`.

## Acceptance criteria

- `AC-REL-1` Pushing a `patch-*` tag produces a GitHub Release with every
  artifact in the table and a `SHA256SUMS` file.
- `AC-REL-2` A failing build publishes no release and no partial assets.
- `AC-REL-3` `version.json` in the release matches the loader's embedded
  version and the plugin CRCs.
- `AC-REL-4` No signing key or token appears in the run logs or artifacts.
- `AC-REL-5` A `workflow_dispatch` run can produce a release without a tag.
- `AC-REL-6` The patch release works with the site deploy disabled.

## Test plan

- Run the workflow on a `workflow_dispatch` against a branch and confirm the
  artifacts and checksums.
- Verify a downloaded loader with `sha256sum -c SHA256SUMS`.
- Confirm the launcher's version and CRC checks accept the release's
  `version.json`.
- Grep the run logs for key material (must be empty).

## Open questions

- Should the Windows launcher be Authenticode-signed, and with which certificate?
- Should the patch release also publish a patched APK/IPA, or only the loaders
  and desktop launcher (the mobile patcher is a separate path)?
- Should `release.yml` and `patch.yml` be merged into one workflow, or kept
  separate for the site and tag paths?

## Implementation map

| Path | Role |
|---|---|
| `.github/workflows/patch.yml` | The patch release workflow (this spec). |
| `.github/workflows/site.yml` | Site (Pages) build of the same artifacts. |
| `.github/workflows/release.yml` | Tag and external release workflow. |
| `.github/workflows/ci.yml` | Pull-request and merge-queue checks. |
| `web/tools/bundle-plugins.ts` | Plugin bundles and `version.json`. |
| `crates/patcher/keys/` | Android signing keys and rotation proof. |
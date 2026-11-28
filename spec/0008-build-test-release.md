# Build, Test, and Release

Status: Active
Last updated: 2026-11-28
Applies to: every platform
Requirement prefix: BUILD

## Problem

GumiCord hooks a fast-moving native client on five platforms. A change that
compiles on Windows can fail on arm32, a clean build says nothing about the
bridge, and a release that ships without signing or checksum verification can
break every install. The build and verification steps have to be explicit and
repeatable.

## Goals

- `BUILD-1` Every platform has a documented build command and a known host.
- `BUILD-2` Host tests and locator checks run before a device test.
- `BUILD-3` A feature is verified on the named Phoenix build and platform
  before it is called done.
- `BUILD-4` Release artifacts are signed, checksummed, and reproducible from a
  clean checkout.
- `BUILD-5` Build output is never committed.
- `BUILD-6` A failed locator disables one feature, not the build.

## Build matrix

| Target | Host | Command | Output |
|---|---|---|---|
| Android arm64/armv7 | Linux with Nix, or Windows | `nu scripts/phoenix.nu base.apk config.<abi>.apk config.<dpi>.apk config.<lang>.apk` | Patched split APKs, installed with `adb` |
| Android dev loop | Windows | `.\scripts\dev.ps1` | `dev-fast` build, patched APK, install, launch |
| iOS arm64 | macOS with Xcode | `.github/workflows/ios.yml` | `libphoenix.dylib` for `aarch64-apple-ios` |
| Windows x86-64 | Windows | `cargo build --release -p phoenix-loader -p phoenix-inject` | `phoenix.dll`, `phoenix-inject.exe` |
| Windows dev loop | Windows | `.\scripts\dev.ps1 -Desktop` | DLL, copied plugins, restarted Discord |
| Linux x86-64 | Linux | `cargo build --release -p phoenix-loader` | `libphoenix.so` |
| macOS arm64 | macOS | `cargo build --release -p phoenix-loader` | `libphoenix.dylib` |
| Plugins | Any | `node web/tools/bundle-plugins.ts` | `web/plugins/*.js` |
| Site assets | Linux | `nu scripts/site.nu web` | Loader libs, patcher wasm, `version.json` |

Windows native builds need Rust `stable-x86_64-pc-windows-gnu`, the
`aarch64-linux-android` target, `cargo-ndk`, an NDK, a JDK, and an Android SDK.
Set `LIBCLANG_PATH` to an LLVM `bin` directory. Git for Windows' MinGW can
interfere with host build scripts; keep only `dlltool.exe`, `as.exe`, and their
DLLs on `PATH` for the Android build. The local development environment uses
`work/tools/llvm/bin` and the matching `LIBCLANG_PATH`.

## Fast loop

1. Read `docs/phoenix-356207.md` or `.json` before decompiling. Regenerate the
   schema with `python scripts/extract-schema.py <dir with the splits>` after a
   Phoenix update.
2. Run `.\scripts\dev.ps1 -Test` for the host tests.
3. Use `dev-fast` for iteration: `.\scripts\dev.ps1 -Desktop` on Windows, no
   `-Release`.
4. Use the debug shell for live work:
   - `-HotReload <plugin>` reloads a plugin in about 200 ms.
   - `-Eval "<js>"` runs a snippet, such as `phoenix.ui.root()`.
   - `-Logs`, `-Ops [filter]`, `-Events [filter]`, `-Tree [node]` inspect
     console output, UI ops, events, and the mirrored tree.
   - `-Clear` empties the ring buffers before a repro.
5. On macOS, use `scripts/dev-macos.sh` for the build, copy, relaunch, and
   debug shell. `help` lists the commands.
6. Reserve `-Release` for final verification. It is slower and not needed for
   every iteration.

Keep turns fast: batch reads, edits, and shell steps; use compiled `sigscan` or
`phoenix.native` instead of scanning `Discord.exe` with Python loops. Reserve
high-effort reverse engineering for hard targets and pass exact paths and build
environment in the brief.

## Test gates

### 1. Host tests

`.\scripts\dev.ps1 -Test` runs the host tests for `phoenix-ui-mobile`,
`phoenix-ui-desktop`, and `phoenix-wire`. A change to a shared crate adds tests
there or in the crate it touches.

### 2. Lints

Workspace lints enable clippy pedantic and nursery and deny
`unsafe_op_in_unsafe_fn`. Keep clippy clean on the host,
`aarch64-linux-android`, `armv7-linux-androideabi`, and every affected desktop
or iOS target when touching shared crates. Never widen the workspace lint list.
Scope `#[expect(lint, reason = "...")]` to the one function that needs it.

### 3. Locators

Run `sigscan check` against the installed Phoenix build. It runs every locator
for the platform and exits nonzero on a miss. A new locator needs a case in
`sigscan check` and a spec reference.

### 4. Device or client verification

A clean build proves nothing about the bridge. Test on a device or the running
desktop client:

- Android: `adb install-multiple -r` over the existing `com.discord` so login
  survives. Read `adb logcat -s phoenix` (`-s FridaPlugins` for Frida). Fail on
  `error[E`, `error:`, or a panic, and do not block for minutes waiting on a
  line that needs live chat traffic.
- Settings: `adb shell am start -a android.intent.action.VIEW -d
  discord://app/settings com.discord`.
- UI: `uiautomator dump` and locate views by resource id. Tap by dumped bounds,
  never guessed coordinates.
- Desktop: restart through `dev.ps1 -Desktop`, use `-Logs` and `-Events`, and
  check the GPUI page.
- macOS: `/usr/bin/log stream --predicate 'eventMessage CONTAINS "phoenix:"'`.

If expected logs vanish, check the pid and startup log before debugging. Owners
deploy to the same phone; ask before installing over their build.

### 5. Secret scan

Scan the working tree and history for tokens, authorization headers, invoke
frames, and private data before a release. Only public signing keys belong in
the repository.

### 6. Signing

Verify Android signatures with `apksigner verify --print-certs`. The key is in
`crates/patcher/keys/`, v3 only, with the rotation proof. Never add the old
private key. Read `keys/README.md` before touching signing.

## Definition of done

A change is done when all of these are true:

- The spec has the requirement IDs and the status is updated.
- Host tests pass.
- Clippy is clean on every affected target.
- `sigscan check` passes on the named Phoenix build.
- The feature is verified on the named platform and build, or the spec says
  why it is not.
- No credential, private message, or account data is in the diff, logs, or
  spec.
- No build output (`web/plugins/lib*.so`, `web/pkg/`, `target/`, patched APKs)
  is committed.
- The README or `AGENTS.md` is updated if the build or debug workflow changed.

A feature that cannot be verified stays `Implemented`, not `Verified`, and the
gap is listed in `0009-roadmap.md`.

## Release

1. Bump the workspace version and the loader version used by
   `update::VERSION`.
2. Bundle plugins: `node web/tools/bundle-plugins.ts`.
3. Build the site assets: `nu scripts/site.nu web`.
4. Run `nu scripts/fetch.nu <checkout>` in `gumicord/site` to copy the assets.
5. Sign the APK and IPA artifacts.
6. Write `version.json` with the loader version, plugin CRCs, and launcher
   CRCs.
7. Verify a clean install and an in-place update on each platform that has
   hardware.
8. Push to `main`. CI deploys to `assets.gumicord.dev`, and the site picks it
   up within ten minutes.

Update checks are disabled until GumiCord has its own site. Until then, a
release does not enable the update path and a launcher never downloads Sunbird
assets.

## Versioning

- The workspace version is `0.3.0`.
- The loader version is the dotted date form used by `min-gumicord`, for
  example `2026.11.27`.
- A plugin's `min-gumicord` is compared as a string. An update that needs a
  newer loader waits, and the installed copy keeps working.
- `version.json` is the single source for the loader, plugin CRCs, and launcher
  CRCs.

## Failure handling

| Failure | Response |
|---|---|
| Locator miss | Feature health records it; the feature stays off; `sigscan check` fails CI. |
| Host test failure | Do not build a device artifact. |
| Device crash | Capture `logcat`, disable the feature, fix, and re-test. |
| Signing mismatch | Stop the release; do not ship an APK that cannot install over the previous one. |
| Update checksum mismatch | Abort the update and keep the installed copy. |
| Secret in a diff | Remove it, rotate the credential, and rewrite history if it was pushed. |

## Acceptance criteria

- `AC-BUILD-1` A clean checkout builds the Windows loader and launcher with the
  documented command.
- `AC-BUILD-2` `.\scripts\dev.ps1 -Test` passes on a change to a shared crate.
- `AC-BUILD-3` `sigscan check` fails when a locator pattern is removed, and
  passes on the installed build.
- `AC-BUILD-4` A patched APK installs over the previous one without losing
  login.
- `AC-BUILD-5` `version.json` and the published assets agree on CRCs.
- `AC-BUILD-6` No `target/`, `web/pkg/`, or patched APK is tracked by git.
- `AC-BUILD-7` A feature with a missing locator shows Patch Health and the
  client still starts.

## Open questions

- Should CI run `sigscan check` against a pinned Phoenix build, or only the
  development machine?
- How should iOS verification work without a macOS host in CI?
- Should the site publish a signed manifest in addition to `version.json`?
- What is the rollback plan for a bad loader update?

## Implementation map

| Path | Role |
|---|---|
| `scripts/dev.ps1` | Windows Android and desktop dev loop. |
| `scripts/dev-macos.sh` | macOS dev loop. |
| `scripts/phoenix.nu` | Android build, patch, install, logcat. |
| `scripts/site.nu` | Site asset build. |
| `scripts/gumicord-linux.sh`, `scripts/gumicord-macos.sh` | Desktop installers. |
| `crates/sigscan` | Locator CLI and `check`. |
| `crates/patcher` | APK/IPA patching and signing. |
| `.github/workflows/ios.yml` | iOS dylib build. |

# Roadmap

Status: Active
Last updated: 2026-11-28
Applies to: every platform
Requirement prefix: none (milestones reference requirement IDs)

## Current status

| Area | Status | Evidence or gap |
|---|---|---|
| Fork and rebrand | Verified | Commit `0c895b6`, fork at `gumicord/gumicord`, default branch `master`. |
| Loader and launcher build | Verified | `cargo build --release -p phoenix-loader -p phoenix-inject` succeeds on Windows. |
| Locators on Phoenix 0.1.0.2208 | Verified | `sigscan check` passes every locator, including `text.font_family: 60`. |
| Plugin runtime | Implemented | Code and host tests exist; client verification pending. |
| Theme system | Implemented | Code and parser tests exist; client verification pending. |
| Font changer | Implemented | Upstream `phoenix.fonts` + `font-changer` plugin; Windows verification pending. |
| Android patching | Implemented | Blocked: the APK for the current build is missing. |
| macOS and Linux desktop | Implemented | Blocked: no macOS or Linux host for verification. |
| Updates | Disabled | `SITE` is empty; every check fails closed. |
| Own site | Not started | The site lives in a separate repository. |

## M0: Fork and rebrand

Status: Verified

Scope:

- Fork Sunbird under EUPL-1.2, keep notices, state modifications.
- Rename the product, crates, settings, and launcher to GumiCord.
- Default branch `master`; delete `main`.
- Disable update fetching until GumiCord has its own site.
- Keep the loader and launcher buildable on Windows.

Exit criteria:

- `gumicord/gumicord` is a fork with `upstream` retained.
- The loader and launcher build.
- `sigscan check` passes on the installed Phoenix build.
- No token or private key is tracked.

## M1: Verify plugins and themes

Status: In progress

Scope:

- Open Settings -> GumiCord in the installed Phoenix 0.1.0.2208.
- Toggle a bundled plugin, change a setting, restart, confirm persistence.
- Apply the `desktop-themes` preset, confirm colors change, clear it, confirm
  the stock colors return.
- Unload the theme plugin, confirm the theme clears.
- Install a local plugin and an HTTPS plugin.
- Confirm a throwing plugin shows Failed and the rest stay loaded.

Exit criteria:

- `AC-PLUG-1` through `AC-PLUG-8` checked on Windows.
- `AC-THEME-1` through `AC-THEME-7` checked on Windows.
- Evidence recorded in `0003-plugin-runtime.md` and `0004-theme-system.md`.

Blockers:

- The client must be running the current build with the debug shell enabled for
  the checks that need `-Logs` or `-Events`.
- Do not use real account-mutating requests. Use read-only checks and a 404
  path for writes.

## M2: Font changer on Windows

Status: Implemented, verification pending

Scope (landed from upstream):

- Observe `TextSystem::resolve_font` and rewrite `Font.family`.
- `phoenix.fonts` API: `supported`, `list` (Windows), `set`, `clear`, with owner
  tracking.
- `font-changer` bundled plugin: search installed families, pick, persist in
  plugin storage, apply live.
- `resolve_font` locator in `crates/sigs` and `gpui_font` feature health.

Exit criteria:

- `AC-FONT-1` through `AC-FONT-8` checked on Windows with Phoenix 0.1.0.2208.
- Emoji, icons, and text shaping checked.
- The feature reports unsupported when the locator is removed.
- Evidence recorded in `0005-font-changer.md`.

Remaining work:

- `sigscan check` coverage for `resolve_font`.
- Manual Windows verification and evidence.
- No font-file installation; the changer picks installed fonts only.

## M3: Font changer on macOS and Linux

Status: Planned

Scope:

- macOS: CoreText family substitution in GPUI's macOS text system.
- Linux: fontdb/fontconfig family substitution in GPUI's Linux text system.
- Shared font file validation, config, and settings UI.
- Platform-specific locators and health reporting.

Exit criteria:

- `AC-FONT-1` through `AC-FONT-9` checked on each platform.
- A build without the hook reports unsupported.
- No regression in emoji or icons.

Blockers:

- macOS and Linux hardware for verification.
- GPUI's platform text system differs from DirectWrite; the design note must be
  repeated for each platform.

## M4: Font changer on mobile

Status: Deferred

Scope:

- Android: patch the `font` prop or native text attributes in the UI-op bridge.
- iOS: patch UIKit font attributes through the bridge.
- A settings page that lists installed fonts and applies a choice.

Exit criteria:

- A user font applies to mobile UI text, survives a restart, and resets.
- Emoji and icon glyphs are unchanged.
- The feature reports unsupported on builds without the patch target.

Blockers:

- The current Android APK is missing, so the bridge cannot be tested.
- Mobile fonts are native views, not GPUI. The approach is separate from
  desktop.

## M5: GumiCord site and updates

Status: Blocked on the site

Scope:

- Publish `version.json`, loader libraries, launcher binaries, and plugin
  bundles to `assets.gumicord.dev`.
- Set `SITE` in `crates/runtime/src/update.rs`.
- Verify version comparison, CRCs, and in-place updates.
- Enable the update card and launcher auto-update.

Exit criteria:

- A clean install updates to a newer loader and plugins.
- A checksum mismatch aborts and keeps the installed copy.
- A launcher never downloads Sunbird assets.
- Signing keys and rotation proof are verified.

Blockers:

- The site repository and deployment are separate from this one.
- Update fetching stays disabled until the site exists.

## M6: Stable release

Status: Future

Scope:

- Cross-platform verification on real hardware.
- A security policy and a private reporting path.
- Reproducible release artifacts and a rollback plan.
- Documentation for plugin authors and theme authors.

Exit criteria:

- Every platform in `0001-product.md` is `Verified` or explicitly `Unsupported`.
- No open `AC-SEC-*` failure.
- A user can install, update, and uninstall without editing files by hand.

## Sequencing rules

- A feature that changes a shared crate runs the host tests and clippy on every
  affected target before a device test.
- A feature that adds a locator adds `sigscan check` coverage in the same
  change.
- A feature that cannot be verified on its target stays `Implemented`, not
  `Verified`.
- Security and privacy work is not deferred to the end. A plugin capability
  ships with its permission check.
- Do not enable updates before the site, signing, and checksum path exist.

## Open questions

- Which platform gets hardware verification next after Windows?
- Should the font changer ship before or after the plugin and theme
  verification?
- Is a site milestone required for a public alpha, or can users install from
  source and the launcher?
- What is the support policy for Phoenix builds that GumiCord has not caught up
  with?

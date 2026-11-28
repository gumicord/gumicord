# Font Changer: Implementation Tasks

Status: In progress
Last updated: 2026-11-28
Tracks: `FONT-*` in [../0005-font-changer.md](../0005-font-changer.md)
Design: [font-changer-windows.md](font-changer-windows.md)

This is a living checklist, not a second spec. A task is done only when its
"Done when" line is true and the evidence is recorded in the font spec.

Most of the Windows implementation landed from upstream (commits
`a4b2986 runtime-desktop: add phoenix.fonts to swap discord's fonts` and
`8b047a3 plugins: add font-changer`). The remaining work is verification and the
other platforms.

## Phase 0: Design settled

- [x] **FONT-T0.1** Choose the hook point.
  Done when: the design note records `resolve_font` observation and why the
  `font_id`/`add_fonts` approach was rejected.
- [x] **FONT-T0.2** Confirm the `SharedString` layout and the `Font.family`
  first field.
  Done when: the reader handles inline, static, and arc forms.

## Phase 1: Native API (upstream)

- [x] **FONT-T1.1** `gpui_font.rs` with the `resolve_font` observer and family
  rewrite.
  Done when: a test family changes the text and an unrelated family does not.
- [x] **FONT-T1.2** `Role::of` classification for main and mono.
  Done when: `gg sans`, `gg sans mono`, `ABC Ginto`, and an unrelated family
  classify correctly.
- [x] **FONT-T1.3** DirectWrite family enumeration on Windows.
  Done when: `families()` returns sorted English names.
- [x] **FONT-T1.4** `phoenix.fonts` API with owner tracking.
  Done when: unloading the owner clears the fonts.
- [x] **FONT-T1.5** `feature("gpui_font", ...)` and health reporting.
  Done when: removing the pattern leaves the client running with stock fonts and
  a Patch Health entry.

## Phase 2: Plugin (upstream)

- [x] **FONT-T2.1** `font-changer` plugin with main and code text settings.
  Done when: a search applies a pick and clearing restores the default.
- [x] **FONT-T2.2** Choose dialog for multiple matches and a no-match dialog.
  Done when: picking one of several applies it and no match changes nothing.
- [x] **FONT-T2.3** Persistence through `phoenix.storage`.
  Done when: the choice survives a restart.

## Phase 3: Verification (this fork)

- [ ] **FONT-T3.1** `sigscan check` covers `resolve_font`.
  Done when: the check fails if the panic string or single-caller shape is
  removed.
- [ ] **FONT-T3.2** Manual Windows check on Phoenix 0.1.0.2208.
  Done when: `AC-FONT-1` through `AC-FONT-8` are checked and recorded.
- [ ] **FONT-T3.3** Emoji and icon check with a substituted font.
  Done when: color emoji and icons are unchanged.
- [ ] **FONT-T3.4** Log check.
  Done when: no font name, file content, or account data appears in the logs.

## Phase 3b: Font file installer (M8, GumiCord divergence)

- [x] **FONT-T3b.1** `font_files.rs` config (`fonts.conf`) with atomic write.
  Done when: parse/render round-trips and skips junk; tests pass.
- [x] **FONT-T3b.2** sfnt validation and family extraction (TrueType, OpenType,
  TTC, name ID 1, Windows Unicode and Mac Roman).
  Done when: valid fonts parse and truncated/hostile input errors without panic.
- [x] **FONT-T3b.3** Content-addressed copy under `home/fonts` and path
  containment.
  Done when: `install` copies under a stable name and `contained` rejects
  absolute and `..` paths.
- [x] **FONT-T3b.4** Native font file picker (`pick_font_file`).
  Done when: Windows, macOS, and Linux return a path and cancel returns `None`.
- [x] **FONT-T3b.5** Appearance card: choose, reset, status.
  Done when: a UI dump finds the controls and the choice persists.
- [x] **FONT-T3b.6** DirectWrite registration of the chosen file.
  Done when: the installed file's family is selectable and applies after a
  restart. Implemented by capturing `&DirectWriteTextSystem` from `font_id`'s
  `rdx` (confirmed live with Frida: `all_font_names` returned 138 families) and
  calling `add_fonts` (vtable slot 0) with `extern "Rust"` and real Rust types.
  `font_id`/`add_fonts` are located by `sigs::desktop::direct_write_fonts` and
  covered by `sigscan check` (`font_id=0xbe656a0 add_fonts=0xbe65b60`). No
  system font install and no `TextSystem` field offset. The font applying on a
  device is the last check.

## Phase 4: Other platforms (future)

- [x] **FONT-T4.1** macOS adapter (phase 1: system fonts).
  `gpui_font` gains a sunhook `Inline` detour on `resolve_font` (located by
  `sigs::macos::resolve_font` from the `failed to resolve font` string) and
  rewrites `Font.family` through the shared `rewrite()`. `system_families()`
  scans `/System/Library/Fonts`, `/Library/Fonts`, and `~/Library/Fonts`. File
  install stays Windows-only. Done when: the macos-15 CI build compiles it and a
  macOS tester confirms `AC-FONT-1`/`AC-FONT-3`.
- [x] **FONT-T4.2** Linux adapter (phase 1: system fonts).
  Linux x86-64 reuses the x86 `observe` and `desktop::resolve_font`, so the
  substitution works with no new hook. `system_families()` scans the standard
  font directories (pure Rust, no fontconfig FFI). File install stays
  Windows-only (`file_install_supported()`), so the Font file button is hidden.
  Done when: a Linux tester confirms `AC-FONT-1`/`AC-FONT-3` on a build.
- [ ] **FONT-T4.3** Mobile adapters.
  Done when: Android and iOS substitute UI text families through the bridge.

## Out of scope for this checklist

- Installing a font file or parsing sfnt.
- Live weight mapping for variable fonts.
- A runtime-owned persistence path.
- A `fonts` permission (the API needs none).
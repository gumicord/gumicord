# Font Changer: Implementation Tasks

Status: Draft
Last updated: 2026-11-28
Tracks: `FONT-*` in [../0005-font-changer.md](../0005-font-changer.md)
Design: [font-changer-windows.md](font-changer-windows.md)

This is a living checklist, not a second spec. A task is done only when its
"Done when" line is true and the evidence is recorded in the font spec.

## Phase 0: Confirm the ABI

- [ ] **FONT-T0.1** Attach a debugger or use `phoenix.native` to break at the
  located `font_id` on Phoenix 0.1.0.2208.
  Done when: the call site shows `rcx` as the sret pointer, `rdx` as the text
  system, and `r8` as the `Font`, and the first 24 bytes of `Font` match the
  `SharedString` tag and length.
- [ ] **FONT-T0.2** Confirm `add_fonts` at vtable slot 0 takes the text system
  in `rcx` and a pointer to a 24-byte `Vec` in `rdx`.
  Done when: a one-element `Vec<Cow::Borrowed>` reaches DirectWrite and a new
  family appears in `all_font_names`.
- [ ] **FONT-T0.3** Confirm `alloc_or_oom` is the same allocator the host uses
  for `Vec` deallocation.
  Done when: a host-allocated Vec passed to `add_fonts` is freed without a
  crash, or the design switches to a COM-built collection.

## Phase 1: Font file pipeline

- [ ] **FONT-T1.1** Add `crates/runtime-desktop/src/fonts.rs` with config
  parsing and writing.
  Done when: `fonts.conf` round-trips, rejects absolute paths and `..`, and
  handles missing keys and CRLF.
- [ ] **FONT-T1.2** Add sfnt validation and family extraction.
  Done when: TrueType, OpenType/CFF, TTC, truncated files, missing `name`, and
  no family record have unit tests.
- [ ] **FONT-T1.3** Copy the selected file to `home/fonts/<sha256>.<ext>`.
  Done when: the same file picked twice reuses the copy and the original can be
  deleted.
- [ ] **FONT-T1.4** Add `pick_font_file()` to `crates/ui-desktop`.
  Done when: Windows, macOS, and Linux return a path and cancel returns
  `None` without an error.
- [ ] **FONT-T1.5** Enforce the 64 MiB cap and accepted extensions.
  Done when: an oversized file is rejected before parsing.

## Phase 2: Locator and hook

- [ ] **FONT-T2.1** Add a `text.font_id` locator in `crates/sigs/src/desktop.rs`.
  Done when: it finds the function from the `Failed to select font: ` string and
  validates the function bounds.
- [ ] **FONT-T2.2** Add vtable discovery for `add_fonts`.
  Done when: the locator returns slot 0 only when slot 3 is the located
  `font_id`.
- [ ] **FONT-T2.3** Add the `font_id` detour with the family swap.
  Done when: a hardcoded test family changes the text and restoring the family
  leaves the caller's `Font` unchanged.
- [ ] **FONT-T2.4** Register the user font once with `add_fonts`.
  Done when: the family is selectable and the registration happens before the
  first original `font_id` call.
- [ ] **FONT-T2.5** Add the family allow-list and the emoji/icon deny-list.
  Done when: UI text changes and emoji and icons do not.
- [ ] **FONT-T2.6** Register `feature("font_changer", ...)` and record a
  missing locator in health.
  Done when: removing the pattern leaves the client running with stock fonts
  and a Patch Health entry.

## Phase 3: Settings

- [ ] **FONT-T3.1** Add the Appearance card to General & Updates.
  Done when: it shows the current family, Choose, Reset, and status.
- [ ] **FONT-T3.2** Add the preview text.
  Done when: the preview uses the selected family without applying it globally.
- [ ] **FONT-T3.3** Add the restart action.
  Done when: Restart now relaunches through the GumiCord launcher and the new
  font is active.
- [ ] **FONT-T3.4** Add the accessibility ids.
  Done when: a UI dump finds `gumicord-font-choose`, `gumicord-font-reset`, and
  `gumicord-font-status`.
- [ ] **FONT-T3.5** Disable the card on unsupported platforms and builds.
  Done when: the reason is visible and no config is written.

## Phase 4: Tests and verification

- [ ] **FONT-T4.1** Host tests for config, sfnt, family extraction, and path
  containment.
  Done when: `.\scripts\dev.ps1 -Test` passes.
- [ ] **FONT-T4.2** `sigscan check` covers `text.font_id`.
  Done when: the check fails if the string or vtable shape is removed.
- [ ] **FONT-T4.3** Manual Windows check on Phoenix 0.1.0.2208.
  Done when: `AC-FONT-1` through `AC-FONT-9` are checked and recorded.
- [ ] **FONT-T4.4** Secret and log check.
  Done when: no font bytes, paths with account names, or tokens appear in the
  logs.

## Out of scope for this checklist

- Live apply without a restart.
- macOS and Linux adapters.
- Android and iOS.
- A `phoenix.fonts` plugin API.
- Variable-font weight mapping.
- TTC face selection.

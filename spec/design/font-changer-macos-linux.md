# Font Changer: macOS and Linux Design

Status: Draft
Last updated: 2026-11-28
Applies to: macOS (Apple silicon), Linux (x86-64)
Requirement: `FONT-*` in [../0005-font-changer.md](../0005-font-changer.md)

## What generalizes from Windows

The substitution point is GPUI's core `TextSystem::resolve_font(&self, font:
&Font)`, which is platform-independent (it lives in `gpui-pre`, not in a
platform crate). Observing it and rewriting `Font.family` (the first field, a
`SharedString`) works the same on every platform. The Windows implementation
(`gpui_font.rs`) already does exactly this.

So the family rewrite is not the platform-specific part. The platform-specific
parts are:

1. **The hook mechanism.** Windows uses `phoenix_hook::x86::observe` (an on-entry
   observer). Linux x86-64 can use the same. macOS is arm64, where `observe`
   does not exist; it needs a sunhook-based observer (new code in `phoenix_hook`
   or a dedicated arm64 observer).
2. **The `resolve_font` locator.** `sigs::desktop::resolve_font` is Win64-only.
   macOS and Linux need their own locators (`sigs::macos`, `sigs::linux`) that
   find `resolve_font` from the `failed to resolve font` string.
3. **Font enumeration.** `list()` uses DirectWrite on Windows. macOS uses
   CoreText (`CTFontManagerCopyAvailableFontFamilyNames`); Linux uses
   fontconfig (`FcConfigGetFonts`) or fontdb.
4. **File registration.** `add_fonts` is DirectWrite-only. macOS would use
   CoreText (`CTFontManagerRegisterGraphicsFont`); Linux would add to fontdb.
   This is phase 2; the system-font substitution needs no registration.

## Scope for this milestone

Phase 1 (system fonts only, no file install):

- Substitute `gg sans`/`ABC Ginto` and `gg sans mono` with an installed family,
  chosen from a dropdown, persisted, applied live.
- No font file install on macOS/Linux in phase 1.

Phase 2 (file install, later):

- Register a user font file with the platform text system (CoreText / fontdb).

## Linux (x86-64)

Linux is the more tractable target because it is x86-64, so the existing
`x86::observe` works.

1. **Locator.** Add `sigs::linux::resolve_font` mirroring the Win64 one: find
   `failed to resolve font`, take the containing function, then its caller.
   `sigscan check` covers it on a Linux build.
6. **Hook.** `gpui_font` is currently `cfg(target_arch = "x86_64")`, which
   already includes Linux x86-64. The `observe` call and the family rewrite are
   reused as-is.
7. **Enumeration.** `system_families()` on Linux reads fontconfig
   (`FcConfigGetFonts` + `FcPatternGetString` for the family), or fontdb if
   Phoenix already links it.
8. **File registration (phase 2).** Add the file to fontdb's font set, or write
   to the user font dir and refresh fontconfig. The resolve_font substitution
   then targets the family.

Risk: the Linux GPUI text system may not call `resolve_font` for every run (it
may use a different shaping path). Confirm with a debug log of family names
before relying on it.

## macOS (Apple silicon)

macOS is arm64, so it needs an arm64 observer.

1. **arm64 observer.** Add an on-entry observer to `phoenix_hook` (sunhook-based,
   the same crate Android uses). It must read `x0` (`&self`) and `x1` (`&Font`)
   and allow an on-entry callback that can rewrite the family. This is the
   largest new piece.
7. **Locator.** Add `sigs::macos::resolve_font` from the `failed to resolve
   font` string, returning a `Found<usize>`. `sigscan check` covers it.
8. **Hook.** `gpui_font` gains an arm64 path that installs the observer instead
   of `x86::observe`. The family rewrite is shared.
9. **Enumeration.** `system_families()` on macOS uses CoreText
   (`CTFontManagerCopyAvailableFontFamilyNames`).
10. **File registration (phase 2).** `CTFontManagerRegisterGraphicsFont` with the
    file bytes, then the substitution targets the family.

Risk: the macOS GPUI text system is CoreText-based and may shape through a
different path than `resolve_font` for some runs. Confirm with a family-name
debug log. The arm64 observer must be installed before the render thread exists,
as on Android.

## Risks

| Risk | Impact | Mitigation |
|---|---|---|
| No macOS/Linux hardware | Cannot verify | Mark `Implemented`, not `Verified`; ship behind the feature health |
| arm64 observer is new | Could crash if wrong | Install before threads, validate `x0`/`x1`, wrap the rewrite in `catch_unwind` |
| `resolve_font` not hit on a platform | Font does not change | Log family names; if not hit, find the real shaping entry |
| Locator shape differs per build | Feature off | `sigscan check` per platform; fail closed |
| File registration ABI differs | Phase 2 only | Defer; system fonts cover the MVP |

## Acceptance criteria (phase 1)

- `AC-FONT-M1` On Linux x86-64, picking an installed main font changes UI text
  live.
- `AC-FONT-M2` On macOS arm64, the same.
- `AC-FONT-M3` Emoji and icons are unchanged on both.
- `AC-FONT-M4` A build without the locator reports `supported() === false`.

## Open questions

- Does Phoenix's Linux build link fontconfig or fontdb? That decides the
  enumeration API.
- Is the macOS arm64 observer worth building before a macOS host is available,
  or should macOS wait until Linux is verified?
- Should phase 2 (file install) use CoreText/fontdb, or is installed-font
  substitution enough for the foreseeable future?
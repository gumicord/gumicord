# Font Changer: Windows / resolve_font Design

Status: Implemented
Last updated: 2026-11-28
Observed build: Phoenix 0.1.0.2208
Source reference: `gpui-pre` 0.3.12, `gpui-pre-windows` 0.3.12
Requirement: `FONT-*` in [../0005-font-changer.md](../0005-font-changer.md)

This is a design note, not a contract. The implementation finds the function
from the `failed to resolve font` panic string and its caller. No RVA is
hardcoded at runtime.

## Approach

The first version planned to hook `DirectWriteTextSystem::font_id` and register
a user font file through `add_fonts`. That was rejected in favor of observing
GPUI's higher-level `TextSystem::resolve_font`, because:

- `resolve_font` runs before GPUI's font caches, so a rewrite shows on the next
  layout without clearing caches the runtime does not own.
- It needs no custom font collection, no `add_fonts` ABI, no host allocator, and
  no font file parsing.
- It only touches the family name, so weight, style, features, and fallbacks are
  preserved and DirectWrite keeps its normal glyph fallback.

The tradeoff is that the changer substitutes installed system fonts rather than
installing a font file. That matches the user need (readability and preference)
and keeps the runtime small.

## Text pipeline

```text
Font { family, features, fallbacks, weight, style }
  -> TextSystem::resolve_font(&self, font: &Font) -> FontId   <-- observed here
  -> platform_text_system.font_id(font)
  -> DirectWrite select (custom collection, then system collection)
```

`resolve_font` is the single caller of the cold path that panics with
`failed to resolve font`. Every font passes through it before GPUI's caches.

## Locator

`crates/sigs/src/desktop.rs::resolve_font`:

1. Find the bytes `failed to resolve font` in the image.
2. The message starts with a length byte, so also try the byte before it.
3. Find RIP-relative `lea` references to that address in executable segments.
4. Take each reference's containing function with `Image::function_bounds`.
5. Deduplicate, require exactly one panic function, then take its caller.

`sigscan check` covers the locator. If the string or the single-caller shape is
gone, the feature stays off and Patch Health records `gpui_font`.

## Observer

`gpui_font::hook::install` resolves `resolve_font` and installs an `observe`
hook (an on-entry observer, not a detour that replaces the function). The
observer reads the `&Font` argument from `regs.args()[1]` and may rewrite the
family, then returns so the original runs normally.

On x86-64 the `Font` pointer is the second integer argument. The observer:

1. Reads the active `(main, mono)` pair under a read lock.
2. Returns immediately if both are empty (Discord's fonts).
3. Reads `regs.args()[1]` as the `&Font` pointer, rejecting null.
4. Reads `Font.family`, the first field, as a `SharedString`.
5. Classifies the family with `Role::of`.
6. Writes a static `SharedString` for the chosen family back into the field.

The whole rewrite runs under `std::panic::catch_unwind`, so a malformed value
cannot unwind into the text system.

## SharedString handling

`gpui::SharedString` is 24 bytes:

```text
+0x00  tag: 0..0x18 inline length, 0x18 Static, 0x19 Arc<str>
+0x01  inline bytes (for tag < 0x18), or seven bytes of padding
+0x08  pointer (Static bytes, or ArcInner<str>)
+0x10  length in bytes
```

The reader accepts all three forms:

- `tag < 0x18`: the bytes sit inline after the tag, length `tag`.
- `tag == 0x18`: `ptr` and `len` point at static bytes.
- `tag == 0x19`: the `Arc<str>` bytes follow its two counts at `ptr + 16`.

Text longer than 256 bytes is ignored. The replacement is
`SharedString::from_static(chosen)`, tag `0x18`, so it has no drop glue and no
refcount. Writing over an `Arc` family drops a count the runtime never gives
back, so the old bytes live on; this is bounded by Discord's few families.

## Role classification

```text
family.starts_with("gg sans mono")            -> Mono
family.starts_with("gg sans")                  -> Main
family.starts_with("ABC Ginto")                -> Main
otherwise                                       -> no substitution
```

Only these families change. Emoji, symbol, and icon families are never matched,
so color emoji and icons keep working.

## Family enumeration (Windows)

`gpui_font::dwrite::families` lists installed families through raw COM vtables,
without the `windows` crate:

1. `DWriteCreateFactory` with the shared factory IID.
2. `IDWriteFactory::GetSystemFontCollection` (slot 3).
3. `IDWriteFontCollection::GetFontFamilyCount` (slot 3) and `GetFontFamily`
   (slot 4).
4. `IDWriteFontFamily::GetFamilyNames` (slot 6).
5. `IDWriteLocalizedStrings::FindLocaleName` (slot 4), `GetStringLength`
   (slot 7), `GetString` (slot 8), preferring `en-us`.
6. Release every object, drop empty names, sort case-insensitively, dedup.

This is Windows only. Other targets omit `list()`.

## Why not the font_id approach

The earlier design (see git history) hooked `DirectWriteTextSystem::font_id`,
leaked a `Vec<Cow<'static, [u8]>>` allocated with the host allocator, and called
`add_fonts` through vtable slot 0. It was rejected because:

- It depends on the `add_fonts` ABI and the host allocator matching the
  runtime's assumption.
- It risks a deadlock if `font_id` is ever called with the state lock held.
- It needs font file parsing, a size cap, and a copy under a content hash.
- GPUI caches by `Font` and by substituted family, so a live change still needed
  a restart.

Observing `resolve_font` avoids all of these. The cost is that only installed
fonts can be chosen, which the spec accepts.

## Risks

| Risk | Impact | Mitigation |
|---|---|---|
| Struct layout of `Font` drifts | Wrong field rewritten | Only the first 24 bytes are touched; validate the tag before writing. |
| `SharedString` tag changes | Corrupt font key | Reader accepts inline/static/arc and ignores unknown tags. |
| A panic while rewriting | Crash into the text system | `catch_unwind` around the rewrite. |
| Locator shape changes | Feature off | `sigscan check` fails; Patch Health records it. |
| Family allow-list misses a UI family | Some text stays stock | `Role::of` is the single list; expand after checking a surface. |
| Emoji or icon family matched | Missing glyphs | `Role::of` never matches them; manual check in acceptance. |

## Evidence to collect

- `sigscan check` output for the build, including `resolve_font`.
- A manual before/after on main text and code blocks.
- Emoji and icon checks.
- The families chosen and the surfaces checked, with the build number.

## Open questions

- Do macOS and Linux text systems expose an equivalent single entry point to
  observe? That needs a per-platform design note and hardware.
- Should the observer also cover a future `gg sans` weight or width variant?
- Is a runtime-owned persistence path needed, or is plugin storage enough?

## File registration (M8, GumiCord divergence)

The file installer adds a font file to DirectWrite so its family resolves, then
lets the substitution above target it. It does not need a hardcoded locator: the
`PlatformTextSystem` vtable is discovered from the live object.

`TextSystem` (gpui-pre 0.3.12) has `platform_text_system: Arc<dyn
PlatformTextSystem>` as its first field, so from the `&TextSystem` the
`resolve_font` observer receives:

```text
self + 0x00  Arc data pointer   -> DirectWriteTextSystem
self + 0x08  Arc vtable pointer
vtable + 0x00  add_fonts  (slot 0)
vtable + 0x18  font_id    (slot 3, used only as a sanity check)
```

`font_files::on_resolve_font` runs once, on the first `resolve_font` call after
a file is staged (at startup, from `fonts.conf`):

1. Read `(data, vtable)` from `self`.
2. Validate `data` and `vtable` sit in a readable image segment, and `add_fonts`
   and `font_id` in an executable one, using `phoenix_runtime::target()`. A
   wrong field offset fails these checks, so it falls closed to the UI font
   instead of calling garbage.
3. Build `Vec<Cow<'static, [u8]>>` from the leaked file bytes and call slot 0
   with `data` and a pointer to the `Vec`, the `fn(&self, Vec<Cow>) ->
   Result<()>` layout. The `Vec` is forgotten to avoid a double free through the
   by-value ABI.
4. Log success or the error; never panic (the call is wrapped in
   `catch_unwind`).

The file bytes are staged by `font_files::apply` at startup, so the choice
applies on the next start, matching the settings text. The substitution then
uses the file's family for `gg sans`/`ABC Ginto`, exactly as an installed family
would. The remaining unknown is the `add_fonts` ABI and the field offset on the
real binary, which the segment validation guards but a device run must confirm.
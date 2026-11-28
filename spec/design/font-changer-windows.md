# Font Changer: Windows / DirectWrite Design

Status: Draft
Last updated: 2026-11-28
Observed build: Phoenix 0.1.0.2208, `Discord.exe` 518,388,664 bytes
Source reference: `gpui-pre-windows` 0.3.12, `gpui-pre` 0.3.12
Requirement: `FONT-*` in [../0005-font-changer.md](../0005-font-changer.md)

This is a design note, not a contract. Every RVA below was observed on one
Phoenix build. The implementation must find the function from strings, function
bounds, and vtable shape, and must stay off when the shape does not match.

## Text pipeline

Phoenix's GPUI text stack is:

```text
Font
  -> TextSystem::resolve_font
  -> PlatformTextSystem::font_id
  -> DirectWriteTextSystem::font_id
  -> DirectWriteState::select_and_cache_font
  -> custom_font_collection, then system_font_collection
```

The source snapshot shows:

```rust
pub(crate) struct DirectWriteTextSystem {
    components: DirectWriteComponents,
    state: RwLock<DirectWriteState>,
}

struct DirectWriteState {
    system_font_collection: IDWriteFontCollection1,
    custom_font_collection: IDWriteFontCollection1,
    fonts: Vec<FontInfo>,
    font_to_font_id: HashMap<Font, FontId>,
    font_info_cache: HashMap<usize, FontId>,
    layout_line_scratch: Vec<u16>,
}

fn font_id(&self, font: &Font) -> Result<FontId> {
    let lock = self.state.upgradable_read();
    if let Some(font_id) = lock.font_to_font_id.get(font) {
        Ok(*font_id)
    } else {
        RwLockUpgradableReadGuard::upgrade(lock)
            .select_and_cache_font(&self.components, font)
            .with_context(|| format!("Failed to select font: {:?}", font))
    }
}
```

`select_and_cache_font` searches `custom_font_collection` before
`system_font_collection`, so a font added to the custom collection wins over a
system family with the same name.

`add_fonts` appends font files to `components.builder`, rebuilds the custom
collection, and replaces `custom_font_collection`. Existing `FontInfo` values
keep a clone of the collection they were selected from, so already-issued
`FontId`s stay valid.

## Binary observations

### `font_id`

- RVA `0xbe656a0`, 694 bytes, ending at `0xbe65956`.
- References the UTF-8 string `Failed to select font: ` at RVA `0x1674b6dc`.
- Calling convention: `rcx` is the sret pointer for `Result<FontId>`, `rdx` is
  `&self`, `r8` is `&Font`. The function returns the sret pointer in `rax`.
- Prologue: `push rbp; push r15; push r14; push r13; push r12; push rsi; push
  rdi; push rbx; sub rsp,108h; lea rbp,[rsp+80h]`.
- The fast path locks the `RwLock` at `self+0` and looks in the map at
  `self+0x60`. On a miss it upgrades the lock and calls
  `select_and_cache_font` with `self+8` (the state data) and `self+0x88` (the
  components).

### `select_and_cache_font`

- RVA `0xbe5c350`, 467 bytes, ending at `0xbe5c523`.
- Calling convention observed at the call site: `rcx` is the sret pointer for
  `Option<FontId>`, `rdx` is `&mut DirectWriteState` (`self+8`), `r8` is
  `&DirectWriteComponents` (`self+0x88`), `r9` is `&Font`.
- It calls a helper at `0xbe59460`, then locks and inserts into the state.

### `add_fonts`

- `PlatformTextSystem` vtable slot 0. Trait method
  `add_fonts(&self, fonts: Vec<Cow<'static, [u8]>>)`.
- RVA `0xbe65b60`, 567 bytes, ending at `0xbe65d97`.
- Calling convention observed in the prologue: `rcx` is `&self`, `rdx` points
  to the `Vec<Cow<'static, [u8]>>` (24-byte vector: pointer, length, capacity).
  The function locks the state and iterates 24-byte `Cow` elements.
- It returns `Result<(), anyhow::Error>` as one pointer-sized value in `rax`
  (null is `Ok`).

### Vtable

The `PlatformTextSystem` vtable for the DirectWrite text system was found at
RVA `0x1726e240`:

| Slot | Target | Method |
|---|---|---|
| 0 | `0xbe65b60` | `add_fonts` |
| 1 | `0x6396290` | `set_missing_glyph_sink` (default) |
| 2 | `0xbe61ad0` | `all_font_names` |
| 3 | `0xbe656a0` | `font_id` |
| 4 | `0x45600` | `prewarm_fonts` (default) |
| 5 | `0xbe61240` | `font_metrics` |
| 6 | `0xbe64a40` | `typographic_bounds` |
| 7 | `0xbe65510` | `advance` |
| 8 | `0xbe61cf0` | `glyph_for_char` |
| 9 | `0xbe64c00` | `glyph_raster_bounds` |
| 10 | `0xbe61eb0` | `rasterize_glyph` |
| 11 | `0xbe602c0` | `layout_line` |
| 12 | `0xf121c70` | `recommended_rendering_mode` |

Slot 3 is confirmed by the `font_id` string reference. The other slots are
inferred from the trait order and the source. The implementation should use
slot 0 only after validating that slot 3 is the located `font_id` and that the
vtable is a contiguous array of code pointers.

### Struct layout

From the call site and the runtime's existing `SharedString` code:

```text
DirectWriteTextSystem
  +0x00  RwLock word for state
  +0x08  DirectWriteState data
  +0x88  DirectWriteComponents

DirectWriteState
  +0x00  system_font_collection
  +0x08  custom_font_collection
  +0x10  fonts Vec (24 bytes)
  +0x28  ...
  +0x60  font_to_font_id map
  +0x88? ...
```

The exact state field offsets beyond `font_to_font_id` are not needed. The
`components` pointer at `self+0x88` is used only if the implementation calls
the inherent `add_fonts` instead of the trait method.

`gpui::SharedString` is 24 bytes, as used by
`crates/runtime-desktop/src/gpui.rs`:

```text
+0x00  tag: 0x18 static, 0x19 Arc<str>
+0x01  seven bytes of padding
+0x08  pointer to the bytes, or to ArcInner<str>
+0x10  length in bytes
```

`Font` starts with `family: SharedString` at offset 0. The remaining fields are
`features` at 24, `fallbacks` at 32, `weight` at 40, and `style` at 44. The
substitution only touches the first 24 bytes.

## Hook design

Hook `font_id` at its entry, not `select_and_cache_font`.

Reasons:

- `font_id` runs before the state lock is taken, so the hook can call
  `add_fonts` (which takes the write lock) without deadlocking.
- `font_id` receives `&self` and `&Font` directly.
- `select_and_cache_font` runs with the state lock held. Calling `add_fonts`
  there would deadlock.

Detour shape:

```rust
type FontIdFn =
   unsafe extern "C" fn(sret: *mut u8, this: *mut u8, font: *mut Font) -> *mut u8;

unsafe extern "C" fn font_id_detour(
   sret: *mut u8,
   this: *mut u8,
   font: *mut Font,
) -> *mut u8 {
   // 1. If enabled and the family is substitutable, ensure the user font is
   //    registered once. `add_fonts` is called with `this` and a host-allocated
   //    Vec<Cow<'static, [u8]>>.
   // 2. Save the 24-byte family field, write a leaked static SharedString for
   //    the user family, call the original, restore the family.
   // 3. Return the original's sret pointer.
}
```

The family swap is a 24-byte copy. The replacement is
`SharedString::from_static(leaked_family)`, tag `0x18`, so it has no drop glue
and no refcount. The original `SharedString` is restored before returning, so
the caller's `Font` is unchanged and remains a valid hash-map key.

`TextSystem::resolve_font_uncached` caches the original `Font` key after the
call. The temporary swap therefore gives the original family the `FontId` of
the user font, and later lookups for that family hit the outer cache without
entering the hook again. The `DirectWriteState::font_to_font_id` map is keyed by
the substituted family, which also avoids repeated work.

### Registering the font

`add_fonts` takes ownership of a `Vec<Cow<'static, [u8]>>`. The Vec's buffer
must be allocated and freed by the same allocator. The runtime already locates
Phoenix's `alloc_or_oom(align, size)` for `SharedString::from_str`. Use it to
allocate the one-element `Cow` array:

```rust
let layout = Layout::new::<Cow<'static, [u8]>>();
let raw = alloc_or_oom(layout.align(), layout.size()).cast::<Cow<'static, [u8]>>();
raw.write(Cow::Borrowed(font_bytes));
let fonts = Vec::from_raw_parts(raw, 1, 1);
```

The font bytes themselves are `Cow::Borrowed` from a leaked `Box<[u8]>`, so the
host only frees the Vec buffer, which came from its own allocator. If
`alloc_or_oom` is unavailable, do not call `add_fonts`; report the feature as
unsupported.

Call `add_fonts` once, on the first substitutable `font_id` call, before calling
the original. If it returns an error, log the family and error, mark the
feature unhealthy, and leave the font unsubstituted.

### Locator

The `text.font_id` locator should:

1. Find the UTF-8 bytes `Failed to select font: ` in `.rdata`.
2. Find RIP-relative references to that string in executable segments.
3. For each reference, get the containing function with
   `Image::function_bounds`.
4. Validate that the function contains a `call` whose target is a function
   that references `Failed to get system font collection` or otherwise matches
   `select_and_cache_font`'s shape. At minimum, validate the prologue and that
   the function is at least 400 bytes.
5. Find a pointer to the function in `.rdata` with `pointers_to`.
6. Validate that the pointer sits at slot 3 of a table whose slot 0 points to a
   function that iterates 24-byte elements and locks a `RwLock`.
7. Return both `font_id` and `add_fonts`.

`sigscan check` must cover the locator. If any step fails, the feature stays
off.

## Restart and cache invalidation

`TextSystem::resolve_font` caches by `Font`, and `DirectWriteState` caches by
the substituted family. A live family change leaves old entries in both maps.
The runtime does not own either map, so v1 applies the setting on the next
start. The settings card writes the config and offers "Restart now" through the
existing launcher-aware restart script.

If live apply is needed later, the options are:

- Hook `TextSystem::resolve_font` and clear its map, which requires the
  `TextSystem` pointer and its map layout.
- Use a generation counter in the family name and make every call miss, which
  leaks cache entries and does not force existing layouts to re-shape.
- Recreate the window or renderer, which is more invasive than a restart.

## Risks

| Risk | Impact | Mitigation |
|---|---|---|
| Struct layout drifts between Phoenix builds | Hook reads the wrong components pointer | Locate `add_fonts` from the vtable and use only `self`; do not read `components` unless necessary. |
| `add_fonts` ABI differs from the inference | Crash on first text layout | Validate the vtable slot and the 24-byte `Cow` iteration before enabling. |
| Host allocator differs from the runtime's assumption | Cross-allocator free | Use `alloc_or_oom`; if it is missing, disable the feature. |
| `font_id` is called with the state lock already held | Deadlock in `add_fonts` | Register on the first call from `resolve_font`, before the lock; document the assumption. |
| Family allow-list is incomplete | Some UI text stays stock | Log observed family names at debug level, expand the list after checking each surface. |
| Emoji or icon family is substituted | Missing glyphs or broken icons | Explicit deny-list and a manual emoji/icon check in acceptance. |
| User font has no bold or italic face | Bold text looks regular | Accept for v1; note it in the settings help text. |
| Font file is hostile | Parser crash or DirectWrite crash | Bounds-check the sfnt, cap size, reject on error, keep stock fonts. |
| `SharedString` tag changes | Family swap corrupts the font key | Validate the tag and length before swapping; fail closed. |

## Evidence to collect

- `sigscan check` output for the build, including `text.font_id`.
- The family names Phoenix requests, from a debug-only log line that prints
  only the family, never the text.
- A manual before/after on Settings, channel list, message text, composer, and
  a modal.
- Emoji and icon checks.
- The exact `add_fonts` return value on success and on a rejected font.

## Open questions

- Is the trait method `add_fonts` at slot 0, or does the binary use an inherent
  method with a different argument order? The prologue reads `rdx` as the Vec,
  which matches the trait method. Confirm with a debugger breakpoint before
  shipping.
- Does `add_fonts` need to be called before any `font_id` call, or is the first
  `font_id` call early enough? The first call is before the original selects,
  so it should be. Confirm by checking that the first UI text uses the user
  font.
- Does Phoenix call `add_fonts` again after startup with its embedded fonts,
  replacing our custom collection? If so, the hook must re-add the user font
  after any host `add_fonts` call. Watch for this in testing.

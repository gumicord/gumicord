# Font Changer

Status: Implemented
Last updated: 2026-11-28
Applies to: Desktop Phoenix, Windows first
Requirement prefix: FONT

## Problem

Phoenix embeds its UI fonts (`gg sans`, `gg sans mono`, `ABC Ginto`) and has no
font setting. Users who need a different font for readability, accessibility, or
preference cannot change it without patching the binary. Gumicord swaps the
requested family for an installed system font at text-layout time, so the change
is live, needs no restart, and resets cleanly.

## Goals

- `FONT-1` A user can choose a main font and a code font from the fonts
  installed on their system.
- `FONT-2` The choice applies live, without a restart, the next time text is
  laid out.
- `FONT-3` The choice persists across restarts and can be reset to Phoenix's
  fonts.
- `FONT-4` Emoji, symbol glyphs, and icon fonts keep rendering correctly,
  because only text families are substituted.
- `FONT-5` A build whose text system cannot be hooked reports the feature as
  unsupported instead of crashing.
- `FONT-6` The font changer is a thin plugin over a native `phoenix.fonts` API.
  The API is always present; the plugin supplies the search-and-pick UI.
- `FONT-7` Font names and settings stay local. Nothing is uploaded or logged.
- `FONT-8` (Gumicord divergence, Accepted) Install a font file: accept any
  `.ttf`, `.otf`, or `.ttc` the user picks, validate it, copy it under
  `home/fonts`, and register it with DirectWrite so it applies after a restart.
  This is the lead signature feature (`PROD-10`, roadmap M8) and is not in
  upstream Sunbird, which only substitutes installed families.

## Non-goals

- Installing a font file. The changer picks from fonts already installed in the
  operating system. Shipping or parsing `.ttf`/`.otf` files is out of scope.
- Changing font size, line height, letter spacing, or text scaling.
- Per-channel, per-guild, or per-plugin fonts.
- Downloading fonts from the network.
- Substituting emoji, icon, or symbol families.
- Mobile fonts in this milestone. See the platform table.

## User experience

The `font-changer` bundled plugin adds two settings on its page in
Settings -> Gumicord:

| Setting | Type | Behavior |
|---|---|---|
| Main font | text | Type a search; the plugin matches installed families and stores the pick. Empty restores Phoenix's main font. |
| Code font | text | Same, for `gg sans mono` (code blocks). Empty restores Phoenix's code font. |

Typing a search does not apply immediately. The plugin searches
`phoenix.fonts.list()`, and:

- An exact case-insensitive match is applied at once.
- Several matches open a choose dialog (up to 30 shown); picking one applies it.
- No match shows a "No fonts found" dialog and changes nothing.
- Clearing the field deletes the stored pick and restores Phoenix's font.

The chosen family name is stored in the plugin's `phoenix.storage` under `main`
and `mono`. On load the plugin calls `phoenix.fonts.set` with the stored names,
so the choice survives a restart. The change is visible as soon as GPUI lays out
text again, usually the next frame or scroll.

Unloading or disabling the plugin clears the fonts and restores Phoenix's,
because `phoenix.fonts` tracks the owning plugin the same way `phoenix.themes`
does.

### Built-in Appearance card (Gumicord divergence)

Settings -> Gumicord -> General & Updates has an Appearance card that works with
all plugins disabled:

- A **System font** row opens a dropdown anchored below it (an absolutely
  positioned overlay, so the page does not grow), listing installed families;
  picking one applies it immediately and persists in `fonts.conf`.
- A **Font file** button installs a `.ttf`/`.otf`/`.ttc`/`.otc` file (validated,
  copied under `home/fonts`, registered with DirectWrite) and applies after a
  restart.
- **Reset** restores Phoenix's fonts.

A system family needs no registration (it is installed); a file family is
registered with DirectWrite's `add_fonts` (see the design note). Both target the
same substitution, so emoji and icons are untouched.

## API

`phoenix.fonts` is present on desktop builds. It needs no permission, like
`phoenix.themes` and `phoenix.spotify`.

```ts
interface Fonts {
  supported(): boolean;
  list?(): string[];                         // Windows only
  set(fonts: { main?: string; mono?: string }): void;
  clear(): void;
}
```

- `supported()` is true when the text system was hooked on this build.
- `list()` returns installed families by their English name, sorted. It is
  Windows only and absent elsewhere.
- `set({ main, mono })` substitutes the two roles. An empty or missing field
  keeps Phoenix's font for that role.
- `clear()` restores both roles.

## Substitution

The runtime observes GPUI's `TextSystem::resolve_font(&self, font: &Font)` on
entry, before GPUI's caches. It reads the requested `Font.family` (the first
field, a `SharedString`) and rewrites it:

| Requested family | Role | Replaced by |
|---|---|---|
| `gg sans mono` | Code | the `mono` choice |
| `gg sans`, `ABC Ginto` | Main | the `main` choice |

Only these families are substituted. Every other family, including emoji
(`Segoe UI Emoji`, `Noto Color Emoji`, `Apple Color Emoji`), symbols, and icon
fonts (`Segoe Fluent Icons`, `Segoe MDL2 Assets`, `ic_mana`), is left untouched,
so glyphs and icons keep working. The rest of the `Font` (weight, style,
features, fallbacks) is preserved; only the family changes. DirectWrite then
selects the nearest face in the chosen family and falls back normally for
missing glyphs.

A family the system cannot find falls back to GPUI's UI font, exactly as GPUI
does for any unknown family.

## Persistence

There is no `fonts.conf` and no font file copy. The `font-changer` plugin owns
persistence through `phoenix.storage` (`home/storage/font-changer.json`). The
runtime only holds the active substitution in memory. This keeps the runtime
free of font-file handling and lets the plugin evolve its UI without a runtime
change.

## Platform behavior

| Platform | Mechanism | Status |
|---|---|---|
| Windows x86-64 | Observe `TextSystem::resolve_font`, rewrite `Font.family` | Implemented |
| Windows arm64 | Not hooked | Unsupported |
| macOS | Not hooked | Unsupported |
| Linux | Not hooked | Unsupported |
| Android | Not hooked | Deferred |
| iOS | Not hooked | Deferred |

`is_supported()` is gated on `target_arch = "x86_64"` and the hook being
installed. On other targets the API is present but `supported()` is false, the
plugin logs that fonts cannot be changed, and nothing is substituted.

## Failure modes

| Condition | What the user sees | What the system does |
|---|---|---|
| Build without the hook | Plugin logs "this Discord build's fonts can't be changed". | `supported()` is false; no substitution. |
| Locator miss | Patch Health lists `gpui_font`. | The feature stays off; stock fonts remain. |
| Unknown family name typed | Choose dialog or no-op. | Falls back to GPUI's UI font, as for any unknown family. |
| Plugin unloaded | Phoenix's fonts return. | Owner check clears the substitution. |
| Second plugin sets fonts | The newer plugin owns the substitution. | The first plugin no longer owns it. |
| A panic while rewriting | Text still draws. | The hook wraps the rewrite in `catch_unwind`. |

## Security and privacy

- Font names come from the OS font collection and the plugin's own storage.
  They are not logged and not uploaded.
- The hook reads only the `Font.family` field of a live `&Font` and writes a
  static `SharedString` back. It never reads message content or account data.
- The rewrite is bounded: family text longer than 256 bytes is ignored, and the
  whole rewrite runs under `catch_unwind` so a malformed value cannot unwind
  into the text system.
- No new permission is introduced. `phoenix.fonts` is always present and only
  changes local rendering.

See `0007-security-and-privacy.md`.

## Acceptance criteria

- `AC-FONT-1` Picking an installed main font changes UI text live, without a
  restart.
- `AC-FONT-2` Clearing the setting restores Phoenix's main font.
- `AC-FONT-3` Color emoji and icons are unchanged with a substituted font.
- `AC-FONT-4` The choice survives a restart through the plugin's storage.
- `AC-FONT-5` A build without the hook reports `supported() === false` and the
  plugin logs that fonts cannot be changed.
- `AC-FONT-6` Unloading the `font-changer` plugin restores Phoenix's fonts.
- `AC-FONT-7` `list()` returns sorted English family names on Windows and is
  absent elsewhere.
- `AC-FONT-8` No font name, file content, or account data appears in logs.

## Test plan

### Host tests

- `gpui_font::dwrite::families` parsing against a live factory (manual, Windows).
- `Role::of` classification for `gg sans`, `gg sans mono`, `ABC Ginto`, and an
  unrelated family.
- The `SharedString` inline/static/arc text reader with short and long families.
- Owner tracking: set, replace, clear, unload owner, unload non-owner.

### Locator and build checks

- `sigscan check` covers `resolve_font`: it finds the function from the
  `failed to resolve font` panic string and its caller.
- Clippy clean on the host and `x86_64-pc-windows-gnu`.

### Client checks

On Windows with Phoenix 0.1.0.2208:

1. Open the `font-changer` plugin page.
2. Search for a distinctive installed font, pick it, confirm the main text
   changes live.
3. Pick a code font, confirm code blocks change.
4. Confirm emoji and icons are unchanged.
5. Clear both, confirm Phoenix's fonts return.
6. Restart, confirm the choice persisted (or was cleared).
7. Disable the plugin, confirm the fonts return.

Record the build number, the families chosen, and the surfaces checked. Do not
capture private message content.

## Open questions

- Should macOS and Linux get adapters that hook their platform text systems the
  same way? That needs hardware and a per-platform design note.
- Should `list()` exist on macOS and Linux, or only where DirectWrite is used?
- Should the plugin cap the choose dialog beyond 30 matches, or page through
  them?
- Is a runtime-owned persistence path needed, or is plugin storage enough?

## Implementation map

| Path | Role |
|---|---|
| `crates/runtime-desktop/src/gpui_font.rs` | `resolve_font` observer, family rewrite, DirectWrite family enumeration. |
| `crates/runtime-desktop/src/js/fonts.rs` | `phoenix.fonts` API and plugin ownership. |
| `crates/runtime-desktop/src/lib.rs` | `feature("gpui_font", ...)` registration. |
| `crates/sigs/src/desktop.rs` | `resolve_font` locator. |
| `plugins/font-changer/` | Bundled search-and-pick plugin. |
| `crates/runtime/phoenix.d.ts` | `Fonts` interface. |
| `spec/design/font-changer-windows.md` | `resolve_font` hook design and observed build data. |
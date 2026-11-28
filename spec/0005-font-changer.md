# Font Changer

Status: Accepted
Last updated: 2026-11-28
Applies to: Desktop Phoenix, Windows first
Requirement prefix: FONT

## Problem

Phoenix embeds its UI fonts and has no font setting. Users who need a different
font for readability, accessibility, or preference cannot change it without
patching the binary. A font changer must replace UI text reliably, keep emoji
and icon glyphs working, survive a restart, and never leave the client unable
to draw text.

## Goals

- `FONT-1` A user can choose a font file from Settings and apply it to Phoenix's
  UI text.
- `FONT-2` The choice persists across restarts and can be reset to Phoenix's
  stock fonts.
- `FONT-3` Emoji, symbol glyphs, and icon fonts keep rendering correctly.
- `FONT-4` Text shaping, weights, and fallback for missing glyphs keep working.
- `FONT-5` A malformed, missing, or unsupported font file is rejected with a
  visible message and the stock font stays in use.
- `FONT-6` The feature is built into GumiCord, not a plugin, so it works with
  all plugins disabled.
- `FONT-7` A Phoenix build where the text-system hook cannot be found reports
  the feature as unsupported instead of crashing.
- `FONT-8` Font files and settings stay local. Nothing is uploaded or logged.

## Non-goals

- Changing font size, line height, letter spacing, or text scaling. Those are
  separate accessibility features.
- Per-channel, per-guild, or per-plugin fonts.
- Downloading fonts from the network.
- A font marketplace or a system font browser in the first milestone.
- Changing mobile fonts in the first milestone. See the platform table.
- Bypassing font licensing. The user supplies the font file.

## User experience

The font changer lives in Settings -> GumiCord -> General & Updates, in an
Appearance card. It is a built-in section, not a plugin page, so it remains
available when every plugin is off.

| Control | Behavior |
|---|---|
| Current font | Shows "Default" or the family name read from the selected file. |
| Choose font file... | Opens the native file picker filtered to `.ttf`, `.otf`, `.ttc`, `.otc`. |
| Preview | Renders a short sample in the selected font without applying it globally. |
| Reset | Removes the selection and restores Phoenix's fonts on the next start. |
| Restart now | Restarts Phoenix through the existing GumiCord launcher so the change takes effect. |
| Status | Shows "Applies after restart", "Unsupported on this build", or a specific error. |

Accessibility ids:

- `gumicord-font-choose`
- `gumicord-font-reset`
- `gumicord-font-status`
- `gumicord-font-preview`

The first milestone applies a font after a restart. GPUI caches font ids and
shaped text, so changing the family under a live client would require clearing
caches that the runtime does not own. A restart is predictable and keeps the
first version small. Live apply is a later milestone.

## Font pipeline

1. **Pick.** The native picker returns a path. Only a regular file with an
   accepted extension is allowed.
2. **Read.** Read at most 64 MiB. A larger file is rejected before parsing.
3. **Validate.** Check the sfnt signature and table directory bounds. Read the
   `name` table for a family name (name ID 1, Windows Unicode or Macintosh
   Roman record). A file with no usable family name is rejected.
4. **Copy.** Copy the bytes to `home/fonts/<sha256>.<ext>`. The content hash
   deduplicates repeated picks. The original file may be moved or deleted
   afterwards without breaking the setting.
5. **Persist.** Write `home/fonts.conf` atomically.
6. **Restart.** On the next start, the runtime loads the font before the first
   UI text is laid out.
7. **Register.** Add the font bytes to DirectWrite's custom font collection.
8. **Substitute.** When GPUI asks for a UI text family, use the user family
   instead. Leave emoji, symbol, and icon families alone.

## Configuration

`home/fonts.conf` is a small `key=value` file, matching `launcher.conf` so it
stays readable without a parser dependency:

```text
enabled=true
family=JetBrains Mono
file=fonts/9f2c1a...e7.ttf
original_name=JetBrainsMono-Regular.ttf
```

Rules:

- `enabled` is `true` or `false`.
- `family` is the family name read from the font's `name` table. It is used for
  display and for the substitution target.
- `file` is relative to GumiCord's home. Absolute paths and `..` components are
  rejected.
- `original_name` is display-only. It is never used to open a file.
- A missing or unreadable `file` disables the setting and logs a warning with
  the path, not the file contents.
- The file is written to a temporary sibling and renamed, so a crash cannot
  leave a half-written config.

## Family substitution

Phoenix requests several families. The first milestone substitutes an
allow-list of UI text families:

- `.SystemUIFont`
- `gg sans`
- `Discord`
- `Noto Sans`

The list is expanded only after observing a family in a debug log and
confirming that replacing it does not break a UI surface. Families that must
never be substituted:

- Emoji: `Segoe UI Emoji`, `Noto Color Emoji`, `Apple Color Emoji`,
  `Twemoji Mozilla`.
- Symbols and icons: `Segoe UI Symbol`, `Segoe Fluent Icons`,
  `Segoe MDL2 Assets`, `Font Awesome`, `Material Icons`, `ic_mana`.
- Monospace families used by code blocks, unless a future setting explicitly
  opts in.

The substitution preserves the rest of the `Font`: weight, style, features, and
fallbacks. DirectWrite selects the nearest face in the user family. If the user
font has only a regular face, bold text uses that face instead of a synthesized
bold; the spec accepts this for v1 and notes it in the UI only if it looks
wrong.

If the user font lacks a glyph, DirectWrite's normal fallback stack handles it,
including color emoji. The user font does not need to cover every script.

## Platform behavior

| Platform | Mechanism | Status |
|---|---|---|
| Windows | DirectWrite custom font collection plus a `font_id` hook | First milestone |
| macOS | CoreText font descriptor substitution in GPUI's macOS text system | Planned |
| Linux | fontdb/fontconfig family substitution in GPUI's Linux text system | Planned |
| Android | UI-op `font` prop or native text attributes | Deferred |
| iOS | UIKit font attributes through the UI-op bridge | Deferred |

On platforms without an adapter, the Appearance card shows "Not available on
this platform yet" and the rest of GumiCord is unaffected. The setting file is
not written.

## Failure modes

| Condition | What the user sees | What the system does |
|---|---|---|
| File too large | "Font file is too large (max 64 MiB)." | Rejects before reading the whole file. |
| Not a font | "This file is not a supported font." | Rejects on the sfnt signature or table bounds. |
| No family name | "This font has no usable family name." | Rejects and keeps the previous setting. |
| File deleted after selection | "The selected font file is missing." | Falls back to stock fonts and leaves the setting visible so it can be reset. |
| DirectWrite rejects the font | "Phoenix could not load this font." | Keeps stock fonts; logs the family and error, not the bytes. |
| Hook not found | "Font changing is not supported on this Phoenix build." | Feature health records the miss; stock fonts stay. |
| Unsupported platform | "Not available on this platform yet." | Card is disabled. |
| Restart not available | "Restart Phoenix to apply." | The user restarts manually; the setting is already saved. |

## Security and privacy

- Font files are untrusted input. The parser validates bounds and never
  panics. A malformed file returns an error.
- The file is copied under a content hash. The original path is not persisted
  beyond `original_name`, and no file outside GumiCord's home is opened after
  the picker returns.
- Font bytes are never logged, uploaded, or sent to a plugin.
- The feature does not need the network, Discord's API, or a plugin permission.
- A font file can be large; the 64 MiB cap bounds memory and parse time.

See `0007-security-and-privacy.md`.

## Plugin API

There is no `phoenix.fonts` API in the first milestone. A plugin-accessible font
setter would be a capability that can change every surface of the client, and
the permission model has no `fonts` permission yet. The built-in settings
section covers the user-facing requirement.

If a plugin API is added later, it should:

- Require a new `fonts` permission.
- Expose only `supported()`, `current()`, `list()`, and `apply(id)` over files
  already in `home/fonts`, not arbitrary paths.
- Never expose raw file bytes or the ability to read arbitrary files.

## Acceptance criteria

- `AC-FONT-1` Choosing a valid `.ttf` shows its family name, writes
  `fonts.conf`, and after a restart the main UI text uses that family.
- `AC-FONT-2` Reset removes the selection and the next start uses Phoenix's
  stock fonts.
- `AC-FONT-3` Color emoji still render in color with a user font selected.
- `AC-FONT-4` A malformed file is rejected with a message and the client keeps
  drawing stock text.
- `AC-FONT-5` Deleting the copied font file makes the next start fall back to
  stock fonts without a crash.
- `AC-FONT-6` A build without the hook reports the feature as unsupported in
  the Appearance card and in Patch Health.
- `AC-FONT-7` `fonts.conf` rejects absolute paths and `..` components.
- `AC-FONT-8` No font bytes, file contents, or account data appear in logs.
- `AC-FONT-9` The settings section is reachable with every plugin disabled.

## Test plan

### Host tests

- Config parsing and writing: missing keys, unknown keys, CRLF, absolute paths,
  `..`, empty values.
- sfnt validation: TrueType, OpenType/CFF, TTC, truncated header, table offset
  past the end, missing `name`, name with no family record.
- Family extraction: Windows Unicode, Macintosh Roman, UTF-16BE, empty string.
- Size cap and extension checks.
- Path containment for `home/fonts`.

### Locator and build checks

- A `text.font_id` locator in `crates/sigs/src/desktop.rs` finds the DirectWrite
  `font_id` function on the installed build.
- `sigscan check` passes every locator, including the new one.
- The design note `design/font-changer-windows.md` records the observed build
  and the validation shape. No hardcoded RVA is used at runtime.

### Client checks

On Windows with Phoenix 0.1.0.2208:

1. Pick a distinctive font such as a monospace or rounded family.
2. Confirm the preview changes before restart.
3. Restart through GumiCord.
4. Check the channel list, message text, composer, Settings, and a modal.
5. Confirm emoji and icons are unchanged.
6. Reset and restart; confirm the stock font returns.
7. Select a malformed file and confirm the error and stock text.
8. Delete the copied file and restart; confirm the fallback.

Record the build number, the family name, and the surfaces checked. Do not
capture private message content in screenshots.

## Open questions

- Is a restart acceptable for the first release, or is live apply required? The
  current answer is restart, because GPUI's caches are not ours to clear.
- Should the allow-list grow to every non-emoji family, or stay a small list of
  known UI families? The small list is safer until each surface is checked.
- How should a variable font's named instances map to Phoenix's weights?
  DirectWrite picks the nearest axis position; a weight mapping UI may be
  needed later.
- Should TTC files let the user choose a face, or always use the first family?
- Which platform is next after Windows: macOS or Linux? That depends on
  available hardware for verification.
- Is a `fonts` permission worth adding for plugins, or does the built-in
  setting cover every use case?

## Implementation map

| Path | Role |
|---|---|
| `crates/runtime-desktop/src/fonts.rs` | Config, validation, font registration, family substitution. |
| `crates/runtime-desktop/src/gpui.rs` | Host allocator and `SharedString` helpers used by the hook. |
| `crates/runtime-desktop/src/gpui.rs` settings page | Appearance card and actions. |
| `crates/runtime-desktop/src/lib.rs` | `feature("font_changer", ...)` registration. |
| `crates/sigs/src/desktop.rs` | `text.font_id` locator. |
| `crates/ui-desktop/src/lib.rs` | `pick_font_file()` native picker. |
| `crates/runtime-desktop/src/restart.rs` | "Restart now" path. |
| `spec/design/font-changer-windows.md` | DirectWrite hook design and observed build data. |

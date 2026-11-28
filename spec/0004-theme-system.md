# Theme System

Status: Implemented
Last updated: 2026-11-28
Applies to: Desktop Phoenix, Windows first
Requirement prefix: THEME

## Problem

Phoenix has no theme format and no DOM. Users still want the familiar
BetterDiscord/Vencord workflow of dropping a `.theme.css` file into a folder and
switching it on. GumiCord provides that workflow by reading a small, safe subset
of CSS custom properties and recoloring GPUI's scene at draw time.

## Goals

- `THEME-1` A `.theme.css` file can be listed, applied, and cleared from
  Settings and from a plugin.
- `THEME-2` Applying a theme changes Phoenix's colors without a restart.
- `THEME-3` Unloading the plugin that applied a theme restores Phoenix's
  colors.
- `THEME-4` A malformed theme is ignored with a warning. It never crashes the
  renderer.
- `THEME-5` The format is data, not code. No CSS selectors, `url()`, imports, or
  scripts are executed.
- `THEME-6` The same scene hook works across GPUI renderers, so the colors match
  on every window.

## Non-goals

- Arbitrary CSS, DOM, or layout changes.
- Replacing images, icons, or fonts. Fonts have their own spec (`0005`).
- Animations, transitions, or per-component selectors.
- A theme marketplace. The site may list themes later, but the runtime format
  stays the same.

## File format

A theme is a UTF-8 text file whose name ends in `.theme.css`. The optional
header comment supplies the display name:

```css
/* @name Midnight */
:root {
  --bg-primary: #141825;
  --bg-secondary: #0f121c;
  --bg-tertiary: #0b0d14;
  --bg-elevated: #191e2e;
  --accent-color: #7289da;
  --text-normal: #eef1fa;
  --text-muted: #9ba5c0;
  --ui-border-color: #252c42;
  --radius-scale: 100%;
  --override-nitro: on;
}
```

Only the first `@name` in a comment is used. `description` and `authors` are
reserved for a future format and are currently empty in `phoenix.themes.list`.

## Tokens

| Token | Effect | Accepted values |
|---|---|---|
| `--bg-primary` | Main pane background | CSS color |
| `--bg-secondary` | Sidebar background | CSS color |
| `--bg-tertiary` | Server rail and deepest background | CSS color |
| `--bg-elevated` | Popovers, modals, hover surfaces | CSS color |
| `--accent-color` | Blurple accent, links, selected controls | CSS color |
| `--text-normal` | Primary text | CSS color |
| `--text-muted` | Secondary text, placeholders | CSS color |
| `--ui-border-color` | Dividers and control borders | CSS color |
| `--radius-scale` | Multiplies corner radii | Number or percentage, clamped to `0.0..=2.5` |
| `--override-nitro` | Recolors the Nitro gradient tint | `on`/`off`, `true`/`false`, `1`/`0`; default on |

Aliases are accepted for compatibility with common Discord theme files:

- Backgrounds: `--background-tertiary`, `--bg-base-tertiary`, `--bg-1`;
  `--background-secondary`, `--bg-base-secondary`, `--bg-2`;
  `--background-primary`, `--bg-base-primary`, `--bg-3`;
  `--background-floating`, `--background-modifier-hover`, `--bg-4`.
- Accent: `--brand-experiment`, `--brand-500`, `--accent-1`, `--accent-2`.
- Border: `--background-modifier-accent`, `--border-subtle`.
- Text: `--text-primary`, `--text-1`, `--text-2`; `--text-secondary`,
  `--text-3`, `--text-4`.

If a theme sets only one background level, the others are derived from it:
secondary is 80% of primary's lightness, tertiary is 72% of secondary's, and
elevated is primary plus 8%. This keeps a one-color theme coherent instead of
leaving some surfaces stock.

## Application

1. `phoenix.themes.setCss(css)` or `apply(id)` parses the file into a `Theme`.
2. The active theme is stored in a process-wide `RwLock`.
3. GPUI's renderer `draw(&mut self, scene: &Scene)` is hooked on entry.
4. The hook walks the scene's quads, monochrome sprites (icons), and subpixel
   sprites (text) and rewrites their colors in place.
5. `force_redraw()` asks Phoenix to draw again, so the change is visible
   immediately.

The hook recolors:

- Solid quad backgrounds by role: full-window root, server rail, sidebar, main
  pane, header bar, and default.
- Border colors and gradient stops.
- Monochrome icon colors, preserving alpha.
- Text sprite colors, preserving the glyph atlas.

Only one theme is active at a time. Applying a second replaces the first.

## Ownership and clearing

`phoenix.themes.apply` and `setCss` record the calling plugin and, for `apply`,
the file id. `phoenix.themes.clear` clears the theme and the owner.

When a plugin is unloaded, `js/themes.rs` checks whether it owns the active
theme. If it does, the theme is cleared. A theme applied by another plugin is
left alone. This prevents one plugin's reload from wiping another plugin's
theme.

## Limits

- The parser reads custom properties only. Selectors, nested rules, `@media`,
  `url()`, and `!important` are ignored or stripped; they do not execute.
- A color value that cannot be parsed is skipped. The rest of the theme still
  applies.
- `--radius-scale` is clamped. Out-of-range values are ignored.
- A theme with no active token parses as inactive. `set_css` replaces the active
  theme with an empty one, so the colors return to stock.
- The hook is Windows-only today. `supported()` returns false elsewhere, and
  the settings UI hides or disables theme controls.

## Failure modes

| Condition | What the user sees | What the system does |
|---|---|---|
| Theme file missing | The theme is not listed. | `apply` throws "no theme". |
| Invalid color | That token keeps its stock color. | Parser skips the value and logs nothing sensitive. |
| Renderer hook not found | Theme controls report unsupported. | `supported()` is false; colors stay stock. |
| Plugin unloads | Stock colors return. | Owner check clears the theme. |
| Second plugin applies | The newer theme wins. | The first plugin no longer owns the active theme. |

## Security and privacy

Theme files are untrusted text. The parser does not evaluate code, load URLs,
or read files outside the themes folder. `apply` rejects ids containing `/`,
`\`, or `:`, and requires the resolved path to be a file. Theme content is not
logged.

See `0007-security-and-privacy.md`.

## Acceptance criteria

- `AC-THEME-1` Dropping a `.theme.css` file in the themes folder and reloading
  plugins lists it by its `@name`.
- `AC-THEME-2` Applying a preset or file changes backgrounds, accent, text, and
  borders without a restart.
- `AC-THEME-3` `clear()` restores Phoenix's colors.
- `AC-THEME-4` Unloading the plugin that applied the theme restores the colors,
  and unloading a different plugin does not.
- `AC-THEME-5` A file with an invalid color still applies its valid tokens.
- `AC-THEME-6` On a build without the renderer hook, `supported()` is false and
  no colors change.
- `AC-THEME-7` A theme id with a path separator is refused.

## Test plan

### Host tests

- `parse_theme_css` covers every token, aliases, one-level derivation, clamping,
  invalid values, comments, and `@name`.
- Ownership: apply, replace, clear, unload owner, unload non-owner.
- Path traversal rejection for `apply`.

### Client checks

- Apply the bundled Midnight preset from `desktop-themes`, confirm the four
  background levels and accent change.
- Add a file theme, apply it, clear it, reload the plugin, confirm the colors.
- Apply a theme with one invalid token and confirm the rest still changes.

## Open questions

- Should themes be able to set a font family? The font changer owns fonts for
  now; a theme token would create two competing sources of truth.
- Should `--radius-scale` affect only quads drawn by GPUI, or also native
  AppKit/macOS panels? The current hook only sees GPUI scenes.
- How should theme files declare compatibility with a Phoenix build?

## Implementation map

| Path | Role |
|---|---|
| `crates/runtime-desktop/src/theme_css.rs` | Parser, color conversion, token remaps. |
| `crates/runtime-desktop/src/gpui_theme.rs` | Scene draw hook, active theme, file listing. |
| `crates/runtime-desktop/src/js/themes.rs` | `phoenix.themes` API and plugin ownership. |
| `plugins/desktop-themes/` | Bundled preset plugin and settings UI. |
| `crates/sigs/src/desktop.rs` | `SceneDraw` locator. |

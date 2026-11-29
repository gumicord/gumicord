# Settings and Onboarding

Status: Implemented
Last updated: 2026-11-28
Applies to: every platform
Requirement prefix: UI

## Problem

A client mod is only usable if users can find it, understand what is loaded,
and undo a change without editing files. Phoenix has no plugin settings page, so
Gumicord supplies its own inside the client, with the same controls on desktop
and mobile and a first-run flow that explains the launcher options.

## Goals

- `UI-1` Settings -> Gumicord opens the plugin list, catalog, and general
  options on every platform.
- `UI-2` A plugin page shows its version, author, permissions, settings, error
  state, and install origin.
- `UI-3` A user can install from a URL or a local file, edit a plugin's source,
  reload it, and remove it.
- `UI-4` A broken plugin is visible without hiding the others.
- `UI-5` The first launch explains auto-start and auto-update and never asks
  again after the user answers.
- `UI-6` Every control has a stable accessibility id so UI dumps and automated
  checks can find it.
- `UI-7` Unsupported or unhealthy features are explained in place, not hidden
  behind a crash.

## Desktop layout

The desktop page is a GPUI page in User Settings. Its header shows the Gumicord
version, the enabled plugin count, and the DevTools shortcut. Three tabs follow.

### Plugins

- Filter pills: All, Enabled, Disabled.
- Toolbar: Install from URL, Install from file, Reload all.
- One card per plugin with name, version, author, state, and a short
  description.
- Expanding a card shows its settings, permissions, error, and actions: edit,
  reload, remove.
- A setting row opens the one-line editor for text, number, or secret values.
  A select opens a menu. A button runs its handler.
- An error card shows the plugin's last load error and the action that failed.

### Plugin Catalog

- Groups: Desktop, Partial, Other.
- Each row shows the bundled plugin name, description, and whether it is
  installed.
- Install downloads the bundle from the site, checks it, writes it to
  `home/plugins`, and loads it.
- Refresh fetches the catalog again. A fetch failure shows a retry card with
  the reason.

### General & Updates

| Card | Contents |
|---|---|
| Startup | Auto-start at login, auto-update the loader before launch. |
| Developer | Staff unlock, open DevTools, reload all. |
| Patch Health | Features that did not hook on this build and the reason. |
| Updates | Check now, apply updates, current version, last check result. |
| Appearance | Font changer: current font, choose, preview, reset, restart. |

The Appearance card is specified in `0005-font-changer.md`. It appears on
desktop only until the mobile adapters exist.

## Mobile layout

Mobile settings are built from UI ops and follow the same information
architecture: a Gumicord page with plugin rows, a plugin detail page, and a
general page. Native controls differ, but the labels and accessibility ids stay
the same.

UI ops are sent from the settings worker, never the main thread. Phoenix only
honors `WasmRuntime.nativeDispatch` on the `wasm-guest` HandlerThread. A page
that needs to update itself re-sends a patch batch rather than rebuilding the
whole tree.

## Modals and dialogs

| Modal | Used for |
|---|---|
| One-line field | Text, number, and secret settings; install URL. |
| Multiline editor | Plugin source editing. |
| Choose dialog | Plugin prompts such as a profile tab or a confirmation. |
| Native file picker | Installing a `.js` file; choosing a font file on desktop. |
| Toast | Short success or failure messages that do not need a decision. |

The one-line field saves on the keyboard's go key. The code editor keeps the
source in memory until Save. Closing a modal without an answer returns the
caller's default, usually cancel.

## Onboarding

On first launch, a "Welcome to Gumicord" modal explains that Gumicord runs
inside Discord and asks how it should start:

- Auto-start at login.
- Auto-update the loader before each launch.

The answer is written to `launcher.conf` with `onboarded=true` when the user
presses Save & Continue or closes the modal, so it never returns. The launcher
reads the same file, so the settings survive a reinstall of the loader. Closing
without changing a switch keeps the defaults (auto-start on, auto-update on).

The onboarding modal is desktop-only today. Mobile installs are managed by the
OS, so there is no launcher setting to explain.

## Accessibility ids

Desktop and mobile use the same prefixes:

| Prefix | Meaning |
|---|---|
| `gumicord-tab-*` | Tab buttons. |
| `gumicord-filter-*` | Plugin filter pills. |
| `gumicord-toolbar-*` | Install and reload actions. |
| `gumicord-plugin-<name>` | Plugin card. |
| `gumicord-expand-<name>` | Expand or collapse a plugin card. |
| `gumicord-edit-<name>`, `gumicord-reload-<name>`, `gumicord-remove-<name>` | Plugin actions. |
| `gumicord-set-<plugin>-<key>` | A plugin setting row. |
| `gumicord-cat-<name>` | Catalog install row. |
| `gumicord-font-*` | Font changer controls. |
| `phoenix-<title>` | A Gumicord page or section on mobile. |

Tests locate views with `uiautomator dump` by resource id, never by guessed
coordinates. A blind tap once opened a reply draft in a real channel; do not
repeat that.

## Error and empty states

| State | What the user sees |
|---|---|
| No plugins | "Nothing here" with a hint to install one. |
| Plugin failed | The plugin card stays, marked Failed, with the error and a reload action. |
| Catalog offline | A retry card with the fetch error. |
| Updates disabled | The update card says Gumicord has no update site configured. |
| Feature unhealthy | The Patch Health card lists the feature and says the rest works. |
| Font unsupported | The Appearance card is disabled with the reason. |

An error message never includes a token, a request header, a message body, or a
file's contents. It may include a path, a plugin name, a status code, and a
short reason.

## Security and privacy

- Secret settings are masked and redacted from plugin logs.
- The DevTools shell can run code with the Discord session. It is off by
  default on Android and must stay off outside development.
- A plugin's permissions are shown before the user enables it.
- Installing from a URL uses HTTPS and the runtime's host checks.
- The settings page never displays another user's private data.

See `0007-security-and-privacy.md`.

## Acceptance criteria

- `AC-UI-1` Settings -> Gumicord opens on desktop and mobile with the plugin
  list, catalog, and general sections.
- `AC-UI-2` A plugin card shows name, version, author, state, and permissions,
  and expands to its settings.
- `AC-UI-3` Installing from a local `.js` file and from an HTTPS URL both add
  the plugin and load it.
- `AC-UI-4` Editing a plugin's source, saving, and reloading applies the new
  code without restarting the client.
- `AC-UI-5` A plugin that throws on load shows Failed with the error and the
  other plugins stay usable.
- `AC-UI-6` The first launch shows the onboarding modal once; the choice is in
  `launcher.conf` and survives a restart.
- `AC-UI-7` Every interactive control has a `gumicord-*` or `phoenix-*`
  accessibility id that a UI dump can find.
- `AC-UI-8` A missing hook shows Patch Health and does not block the page.

## Test plan

### Host tests

- Modal state transitions: open, answer, cancel, replace.
- Setting field save paths for text, number, secret, select, and button.
- Onboarding config write and read.
- Plugin card state for on, off, failed, and installed-over-bundled.

### Client checks

- Desktop: open the page, install the example plugin, change a setting,
  restart, confirm persistence.
- Mobile: open the page through `discord://app/settings`, dump the view tree,
  tap by resource id, confirm the same controls.
- Failure: install a plugin that throws, confirm the error card and Patch
  Health.

## Open questions

- Should the catalog be available offline from a bundled index, or always
  require the site?
- Should plugin source editing be desktop-only, or should mobile get a
  read-only viewer first?
- How should the settings page present a plugin that needs a newer loader?

## Implementation map

| Path | Role |
|---|---|
| `crates/runtime-desktop/src/gpui.rs` | Desktop page, tabs, cards, actions. |
| `crates/runtime-desktop/src/modal.rs` | One-line, code, choose, and URL modals. |
| `crates/runtime-desktop/src/onboarding.rs` | First-launch modal and `launcher.conf`. |
| `crates/runtime-desktop/src/config.rs` | Launcher config parsing and saving. |
| `crates/runtime-mobile/src/settings/` | Mobile pages built from UI ops. |
| `crates/ui-mobile/src/` | Prop table, templates, motion, mirrored view tree. |
| `crates/runtime/src/lib.rs` | Plugin registry and actions the page calls. |

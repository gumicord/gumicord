# Plugin Runtime

Status: Implemented
Last updated: 2026-11-28
Applies to: every platform
Requirement prefix: PLUG

## Problem

Users need to change Phoenix's behavior without patching it by hand, and plugin
authors need a stable, typed surface instead of obfuscated host internals. The
runtime must load untrusted JavaScript, expose only the capabilities a plugin
declares, and keep one broken plugin from taking down the client or the other
plugins.

## Goals

- `PLUG-1` A plugin is one JavaScript bundle in `home/plugins/<name>.js`.
- `PLUG-2` A bundle starts with `// @key value` header lines. The runtime reads
  them without executing the bundle.
- `PLUG-3` Bundled plugins load first. A file with the same name in
  `home/plugins` overrides the bundled copy.
- `PLUG-4` A plugin can be enabled, disabled, reloaded, and uninstalled at
  runtime. Unloading removes its hooks, settings page, UI, and commands. Its
  storage data stays on disk.
- `PLUG-5` The `phoenix` object is permission-scoped. A capability the plugin
  did not declare is missing or refuses the call.
- `PLUG-6` Settings declared with `phoenix.settings.define` appear on the
  plugin's page and persist across restarts.
- `PLUG-7` `phoenix.storage` persists per-plugin JSON on every change.
- `PLUG-8` `phoenix.on` observes an event after Phoenix handles it;
  `phoenix.hook` can mutate, replace, or drop it before, and observe after.
- `PLUG-9` A plugin error is isolated to that plugin. It is shown on the
  plugin's page and does not stop the runtime.
- `PLUG-10` QuickJS is the only script engine. Plugins do not get a DOM, a
  browser, or Node globals.

## Plugin format

```text
plugins/my-plugin/
  manifest.ts
  src/index.ts
```

`web/tools/bundle-plugins.ts` bundles the TypeScript with esbuild and writes the
manifest as the `// @` lines that open the output. An installed plugin is the
resulting single `.js` file.

```js
// @description Adds a word count below long messages
// @version 1.0.0
// @author you
// @permissions gateway
```

| Header | Meaning |
|---|---|
| `@description` | Shown in Settings and on the site. |
| `@version` | Shown in Settings and used by updates. |
| `@author` | Shown in Settings and on the site. |
| `@enabled false` | Starts off until the user turns it on. |
| `@min-gumicord <version>` | Oldest loader the plugin runs on, compared as the loader's dotted version string. |
| `@permissions <list>` | Space- or comma-separated permission names. |

`warning` and `unlisted` in `manifest.ts` are site and update metadata. They do
not change runtime behavior.

The plugin name is the file name without `.js`, or the folder name for an entry
file such as `index.js`. Names are case-sensitive on disk and compared exactly.

## Lifecycle

| Action | What happens |
|---|---|
| Startup | Read `plugins.json`, load bundled plugins, then load `home/plugins` files that override them. A plugin that is off is not evaluated. |
| Enable | Evaluate the bundle with a fresh `phoenix` object. |
| Disable | Run `onUnload` callbacks, remove hooks, the settings page, UI, and commands. |
| Reload | Disable, then enable with the current source. |
| Install | Write the bundle to `home/plugins/<name>.js`, then load it. A same-name plugin is replaced. |
| Uninstall | Remove the file, unload it, and drop its choices. A bundled plugin falls back to its bundled copy. |
| Update | Replace the file only if the update does not widen permissions and the loader satisfies `min-gumicord`. |

`phoenix.onUnload(cleanup)` runs on disable, reload, and uninstall. Hooks and
settings are removed automatically. Anything else a plugin started, such as a
timer or a native registration, is the plugin's responsibility.

## Permissions

| Permission | Grants |
|---|---|
| `gateway` | Every `phoenix.gateway` event, `phoenix.on`, `phoenix.hook`, and `phoenix.stores`. |
| `discord` | `phoenix.discord` requests and request/response interceptors, made as the user. |
| `http` | `phoenix.fetch` to any host, and images and links Discord draws from any host. |
| `messages` | `phoenix.messages`: reading and rewriting message and composer text. |
| `hooks` | `phoenix.bridge`, the raw view tree, `phoenix.gateway.onSend`, and everything above. |

Rules:

- A capability that is not granted is absent from the `phoenix` object or throws
  a permission error. It is never silently allowed.
- `hooks` implies every other permission.
- Without `http`, a plugin may point Phoenix only at Discord hosts
  (`discord.com`, `discordapp.com`, `discord.gg`, `discordapp.net`).
- An update that asks for a permission the installed copy did not have is
  refused until the user removes and reinstalls the plugin.
- Settings, storage, logging, commands, and high-level UI need no permission.

## Settings

`phoenix.settings.define(schema)` returns a live object. Each property reads the
user's current choice, so plugins should read it where they use it instead of
caching it.

| Type | Value | Notes |
|---|---|---|
| `switch` | boolean | Toggle row. |
| `text` | string | `multiline: true` edits over several lines on desktop. |
| `secret` | string | Masked, and replaced with `[redacted]` in the plugin's log lines. |
| `select` | one of `options[].value` | Rows with a checkmark. Defaults to the first option. |
| `number` | number | Numeric field. |
| `button` | none | Runs `onPress`. |

Text and number fields save when the keyboard's go key is pressed. A `secret`
field starts empty rather than showing the stored value. `onChange` runs after a
successful save.

Settings are stored in `home/plugins.json` by plugin name and key. Uninstalling
a plugin removes its choices. Storage data is not deleted by unload or
uninstall; it stays in `home/storage/<plugin>.json` so a reinstall can read it.

## Storage

`phoenix.storage` is per-plugin JSON:

```ts
phoenix.storage.set("lastSeen", message.id);
const last = phoenix.storage.get<string>("lastSeen");
phoenix.storage.delete("lastSeen");
phoenix.storage.keys();
```

The file is `home/storage/<plugin>.json`. It is written on every change, so a
plugin should not store large blobs or write on every keystroke. Values must be
JSON-serializable.

## Gateway hooks

```ts
phoenix.hook(phoenix.gateway.messageCreate, {
  before(message) {
    message.content += "\n-# edited locally";
  },
  after(message, ok) {
    phoenix.log.debug("handled", message.id, ok);
  },
});
```

- `before` runs before Phoenix's handler. Return a payload to replace it, return
  `false` to drop the event, or return nothing to pass the mutated payload on.
- `after` runs after Phoenix's handler with the payload Phoenix saw. `ok` is
  false when the handler returned an error.
- A replacement payload is re-serialized with `JSON.stringify`. Integers above
  2^53 lose precision. Discord IDs in the typed payloads are strings.
- `phoenix.dispatch(sig, payload)` feeds a payload to Phoenix's own handler,
  skipping every plugin. It works only inside a gateway hook.
- `phoenix.enqueue(sig, payload)` does the same outside a hook, just before the
  next gateway event Phoenix handles.
- `phoenix.on(sig, listener)` observes after Phoenix handles the event and
  cannot change it.

`READY` never passes through the gateway registry on Phoenix 356207. Desktop
parses READY separately, including its settings payload. A plugin that needs
READY data should read the result through the API the desktop runtime exposes,
not assume a gateway hook fires.

## UI and commands

`phoenix.ui` covers buttons, message accessories, decorations, profile content,
dialogs, pages, notifications, clipboard, and toasts. `phoenix.commands` adds
slash commands to the message box. `phoenix.messages` adds local-only messages
and intercepts outgoing text, with the `messages` permission.

The exact members are in `crates/runtime/phoenix.d.ts`. Platform support is
marked with `?`; a plugin must check before calling an optional member. A
desktop-only member is absent on mobile and the reverse.

Three optional desktop APIs need no permission and follow the same
present-or-absent rule: `phoenix.themes` (`.theme.css` recoloring, see `0004`),
`phoenix.fonts` (swap the main and code UI fonts, see `0005`), and
`phoenix.spotify` (turn off specific Spotify behaviors). Each is left out or
reports `supported() === false` on builds where its hook is missing.

## Errors and isolation

- A bundle that throws during evaluation is marked `Failed(error)` and stays
  visible in Settings with the error.
- A throwing hook is logged and skipped for that invocation. Other plugins and
  Phoenix continue.
- A plugin that needs a newer loader than the installed one fails to load and
  its update waits. The reason names `min-gumicord`.
- Malformed headers do not crash the loader. The plugin loads with empty
  metadata and its error is shown.
- The runtime never panics on untrusted plugin input. It returns a JS exception
  or an error state.

## QuickJS constraints

QuickJS is not a browser or Node. Do not assume `window`, `document`, `fetch`
without `phoenix.fetch`, `URLSearchParams`, `setTimeout` beyond what the API
provides, or CommonJS `require`. The bundler produces a single file.

## Security and privacy

- `type: "secret"` settings are scrubbed from every console line by
  `console.rs`. Any new credential-bearing setting must use that type.
- The runtime never logs invoke frames, dispatch frames, request headers, or
  message content on its own.
- Plugin logs are visible in Settings and may be exported for debugging. Treat
  them as user data.

See `0007-security-and-privacy.md` for the full policy.

## Acceptance criteria

- `AC-PLUG-1` Installing a `.js` file with a valid header makes it appear in
  Settings and it can be enabled without a restart.
- `AC-PLUG-2` Disabling a plugin removes its hooks, settings page, UI, and
  commands, and a theme it applied is cleared.
- `AC-PLUG-3` A plugin without `discord` cannot call `phoenix.discord`; the
  member is absent or the call throws a permission error.
- `AC-PLUG-4` A plugin with `type: "secret"` never shows the value in its log
  lines or in Settings after saving.
- `AC-PLUG-5` A `before` hook that returns `false` prevents Phoenix's handler
  from running, and `after` still runs.
- `AC-PLUG-6` A bundle that throws on load shows `Failed` with the error, and
  the other plugins stay loaded.
- `AC-PLUG-7` A plugin with `@min-gumicord` newer than the loader fails to load
  with a clear reason.
- `AC-PLUG-8` Settings and storage survive a client restart.

## Test plan

### Host tests

- Header parsing: every key, empty values, missing `@`, non-banner lines.
- Permission parsing: spaces, commas, unknown names, `hooks` implication.
- Settings values and defaults for every type.
- Installer URL and file parsing, name derivation, and rejection of unsafe
  names.
- Update permission widening.

### Client checks

- Install the example plugin, toggle it, change a setting, restart, confirm the
  setting persisted.
- Install a plugin that throws, confirm the error card and the other plugins.
- Unload `desktop-themes` and confirm the colors return.

## Open questions

- Should `phoenix.storage` batch writes or keep the current write-on-change
  behavior? Write-on-change is simple but can wear flash storage with a chatty
  plugin.
- Should `warning` be shown in Settings as well as on the site?
- How should a plugin declare a dependency on another plugin?

## Implementation map

| Path | Role |
|---|---|
| `crates/runtime/src/js/` | QuickJS engine and `phoenix` object. |
| `crates/runtime/src/permissions.rs` | Permission parsing and URL checks. |
| `crates/runtime/src/installer.rs` | URL, gist, GitHub, and file install. |
| `crates/runtime/src/store.rs` | Per-plugin storage and settings choices. |
| `crates/runtime/src/console.rs` | Log capture and secret redaction. |
| `crates/runtime/src/gateway.rs` | Registry walk and handler swaps. |
| `crates/runtime/phoenix.d.ts` | Public plugin API reference. |
| `plugins/` | Bundled plugins and manifests. |

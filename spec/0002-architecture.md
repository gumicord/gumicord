# Architecture

Status: Active
Last updated: 2026-11-28
Applies to: every platform
Requirement prefix: ARCH

## Context

GumiCord is a native library inside the Phoenix process. It does not proxy the
client, patch its files on disk (except the mobile APK/IPA before install), or
run a separate browser. The library installs hooks, starts a QuickJS runtime,
and gives plugins a typed API that the platform adapter translates into Phoenix
operations.

```text
+------------------------------ Phoenix process ------------------------------+
|                                                                            |
|  Gateway registry   HTTP transport   GPUI / UI ops   DirectWrite / CoreText |
|         ^                  ^                ^                 ^             |
|         | hooks            | hooks          | hooks           | hooks       |
|  +------+------------------+----------------+-----------------+----------+  |
|  | Loader -> platform adapter -> QuickJS runtime -> plugin bundles       |  |
|  |                          phoenix API                                  |  |
|  +-----------------------------------------------------------------------+  |
|                                                                            |
+----------------------------------------------------------------------------+
```

The loader and runtime run in the host process. On mobile, the platform adapter
talks to Phoenix through the guest bridge and UI-op codec. On desktop, it hooks
GPUI builders, native settings, and HTTP vtables directly.

## Components

| Crate or path | Responsibility | Runs on |
|---|---|---|
| `crates/loader` | Native library constructor, image discovery, feature installation, runtime startup. | All |
| `crates/inject` | Windows launcher, install, update, explicit-DLL launch, shortcuts. | Windows |
| `crates/runtime` | QuickJS engine, plugin registry, `phoenix` API, permissions, settings, storage, installer, updates, gateway hooks, debug shell. | All |
| `crates/runtime-desktop` | Desktop `Platform` implementation: GPUI settings, themes, HTTP hooks, tray, accessories, composer, gateway send, READY parsing, restart. | Windows, Linux, macOS |
| `crates/runtime-mobile` | Mobile `Platform` implementation: UI-op bridge, settings pages, UI patches, host calls, file picker, installer. | Android, iOS |
| `crates/hook` | PE/ELF/Mach-O image parsing, pattern scanning, ShadowHook inline hooks, `Image::write_code`. | All |
| `crates/sigs` | Build-independent locators for gateway, UI, HTTP, GPUI, and text-system targets. | All |
| `crates/sigscan` | CLI for `check`, `strings`, `refs`, `dis`, `explain`, `ops`, `source`. | Development host |
| `crates/patcher`, `crates/patcher-web` | APK/IPA patching, signing, and the wasm build used by the site. | Build and site |
| `crates/wire` | Tagged values and bridge frames (`HostCall`, `DispatchEvent`). | All |
| `crates/ui-mobile` | Typed mobile UI-op codec, prop table, templates, motion, mirrored view tree. | Mobile and host tests |
| `crates/ui-desktop` | Desktop primitives: clipboard, URLs, notifications, tray, file pickers, GPUI surface hooks. | Desktop |
| `crates/stand-in`, `crates/stand-in-demo` | Fake gateway library and demo for testing hooks without Discord. | Development |
| `plugins/` | Bundled TypeScript plugins and their manifests. | All |
| `web/`, `scripts/` | Site assets, installers, build and device helpers. | Build and release |
| `docs/phoenix-356207.*` | Extracted Phoenix schema: views, props, host modules, events, icons, accessibility ids. | Reference |

## Startup

The common sequence:

1. Phoenix loads the loader library. On Android the loader is a renamed
   `DT_NEEDED` entry; on Linux it is `LD_PRELOAD`; on macOS it is
   `DYLD_INSERT_LIBRARIES`; on Windows the launcher injects `phoenix.dll`; on
   iOS it is a dylib in the app bundle.
2. The loader constructor starts a named init thread, finds the Phoenix image,
   and resolves the platform's symbols and locators.
3. The platform adapter installs its features. Each feature is wrapped in
   `health::feature(name, ...)`, so a missing locator is recorded instead of
   aborting startup.
4. The runtime creates its home, loads `plugins.json`, loads bundled plugins,
   then loads files in `home/plugins` that override them.
5. The settings entry appears in Phoenix's settings. On desktop it is a GPUI
   page; on mobile it is built from UI ops.

Platform-specific notes:

- **Android:** the patched APK loads `libplm.so`. The JNI bridge patches
  `GuestHost.invoke` and `applyOps` and rebinds `nativeDispatch`. UI ops must
  be sent from the settings worker, never the main thread. Phoenix only honors
  `WasmRuntime.nativeDispatch` on the `wasm-guest` HandlerThread.
- **iOS:** the runtime swaps the dispatch slot in the guest's vtable and the
  call slot in the host callbacks' vtable. It uses Foundation HTTP and a
  bundled SQLite. There is no installer or staff hook.
- **Windows:** the launcher installs itself under `%LOCALAPPDATA%\GumiCord`,
  starts Phoenix with the DLL, and can start a no-plugin fallback when a build
  is not supported. The runtime hooks GPUI builders and native settings.
- **Linux:** the installer writes a launcher that sets `LD_PRELOAD` and starts
  the AppImage or native Phoenix binary. Discord's files are untouched.
- **macOS:** the installer clones `Discord Phoenix.app`, sets
  `DYLD_INSERT_LIBRARIES` in the copy's `LSEnvironment`, ad-hoc signs it, and
  launches the copy. In-place patching is rejected because the bundle needs App
  Management and each update swaps it.

## Data flow

### Gateway event

1. Phoenix dispatches an event through its registry.
2. GumiCord's swapped handler decodes the payload into a JS value.
3. Each plugin's `before` hook runs in registration order. It may mutate the
   payload, return a replacement, or return `false` to drop the event.
4. The original Phoenix handler runs, unless the event was dropped.
5. Each plugin's `after` hook runs with the payload Phoenix saw and an `ok`
   flag.

A replacement payload is re-serialized with `JSON.stringify`, so integers above
2^53 lose precision. Discord IDs in the typed payloads are strings.

### HTTP request

1. Phoenix's HTTP transport calls its vtable entry.
2. Request interceptors run. A plugin may change the body, or return `false` to
   block the request.
3. The host performs the request with its own session headers.
4. Response interceptors run. A plugin may change the status or body.

The `authorization` header, invoke frames, and dispatch frames never reach a log
or a spec. `discord.rs` keeps session headers in memory only.

### UI

- **Mobile:** a plugin registers a page, button, accessory, or patch. The
  platform adapter turns it into UI ops and sends them through the guest
  bridge. The mirrored view tree lets plugins locate nodes by accessibility id
  or text.
- **Desktop:** a plugin registers a page or accessory. The adapter builds GPUI
  elements with the host's builders and writes styles through the known
  `Style` offsets.

### Settings

The settings page reads the runtime registry: plugin name, version, enabled
state, permissions, settings schema, and errors. Actions call back into the
runtime to toggle, configure, reload, install, or uninstall. The page does not
own plugin state; it is a view over `crates/runtime`.

## Filesystem

GumiCord's home is separate from Phoenix's data. The exact path depends on the
platform:

| Platform | Home |
|---|---|
| Windows | `%LOCALAPPDATA%\DiscordPhoenix\gumicord` |
| Linux | `${LIBDISCORD_DATA_DIR:-${XDG_DATA_HOME:-$HOME/.local/share}/discord-phoenix}/gumicord` |
| macOS | `~/Library/Application Support/libdiscord/gumicord` |
| Android | Phoenix's app data directory, under `gumicord` |
| iOS | Phoenix's app data directory, under `gumicord` |

```text
<home>/
  plugins/          installed .js bundles, overriding bundled plugins by name
  themes/           *.theme.css files
  fonts/            user font files, copied and content-addressed
  storage/          <plugin>.json, per-plugin storage
  plugins.json      enabled/disabled choices and installed metadata
  launcher.conf     launcher onboarding, auto-start, and auto-update flags
  fonts.conf        font changer settings (new in 0005)
```

Phoenix's own state, including `files/store/<account>/cache.sqlite`, stays in
Phoenix's data directory. GumiCord reads it only through `phoenix.stores`, with
the `gateway` permission, and never writes it.

## Trust boundaries

| Boundary | Untrusted side | Controls |
|---|---|---|
| Plugin code vs runtime | Plugin JavaScript | QuickJS isolation, permission-scoped `phoenix` object, per-plugin error isolation |
| Plugin network vs host | URLs and images a plugin supplies | `http` permission, Discord host allowlist, image host checks |
| Remote updates vs launcher | `version.json`, loader, plugins, launchers | Version comparison, CRC/checksum checks, HTTPS, signing |
| Font file vs DirectWrite | User-selected `.ttf`, `.otf`, `.ttc` | Size cap, sfnt validation, no panics, fail closed |
| Theme file vs renderer | `.theme.css` text | Custom-property parser only, no CSS execution |
| Debug shell vs local user | Loopback HTTP on `127.0.0.1:4242` | Off by default on Android, opt-in on desktop, token/cookie checks |

## Build-independent locators

Anything that finds an address, offset, or vtable in Phoenix lives in
`crates/sigs` and returns a `Found` value. `sigscan check` runs every locator
for the platform and exits nonzero on a miss. A feature that cannot decode its
locator stays off and reports through `health`.

Rules:

- Never fall back to a hardcoded RVA seen on one build.
- Prefer a unique string plus a code-shape check over a byte pattern alone.
- Validate the function bounds and a nearby call or vtable slot before
  returning a target.
- Keep platform patterns separate. An arm64 byte pattern says nothing about
  arm32, and a Win64 pattern says nothing about macOS.
- Add a locator test that runs against the installed build in CI or in the
  development loop.

## Feature health

Every feature installation goes through `health::feature`. A failure records
the feature name and reason. Settings shows a "Patch Health" card listing the
features that did not hook and stating that the rest of GumiCord works.

A feature must be safe to leave off:

- Gateway hooks: events pass through unchanged.
- Themes: colors stay stock.
- Font changer: text stays in Phoenix's fonts.
- HTTP hooks: requests use Phoenix's behavior.
- Tray and shortcuts: the menu entry is missing, nothing else changes.

## Extension points

- **Plugins:** JavaScript bundles with a manifest, permissions, settings,
  storage, gateway hooks, UI registrations, commands, and HTTP.
- **Themes:** `.theme.css` token remaps on desktop.
- **Fonts:** native text-system family substitution on desktop.
- **Platform adapters:** implement the `Platform` trait and register features in
  `prepare`.
- **Site:** separate repository, consumes the loader, plugin bundles, and
  `version.json` built by `scripts/site.nu` and `web/tools/bundle-plugins.ts`.

## Open questions

- Should desktop features share a single GPUI style hook or install independent
  observers? Independent observers cost more but fail independently.
- How should the runtime expose a native capability such as the font changer to
  plugins without widening the permission model? See `0005`.
- Which locators should move from string scanning to registry walking as
  Phoenix's symbols change?

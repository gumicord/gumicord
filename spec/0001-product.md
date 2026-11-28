# Product

Status: Active
Last updated: 2026-11-28
Applies to: every platform
Requirement prefix: PROD

## Problem

Discord Phoenix is Discord's native Rust client. It ships a fixed set of fonts,
colors, and behaviors, and it has no plugin system. Users who rely on
BetterDiscord or Vencord on the web client lose their plugins, themes, and
accessibility tweaks when they move to Phoenix. Patching Phoenix by hand does
not survive its fast alpha cadence.

GumiCord is a client modification and plugin platform for Phoenix. It loads
inside the client without root, jailbreak, or Xposed, keeps desktop Discord
files untouched, and gives users a sandboxed TypeScript plugin runtime with a
typed API.

## Users

- **Plugin users** want familiar quality-of-life features and a settings page
  inside the client.
- **Plugin authors** want a typed API, a fast reload loop, and clear
  permissions instead of reaching into obfuscated host internals.
- **Theme and font users** want visual customization that applies consistently
  and can be undone.
- **Operators and contributors** need a build that fails closed when Phoenix
  changes, and a privacy posture they can defend.

## Goals

- `PROD-1` Run on Android, iOS, Windows, Linux, and macOS from one codebase.
- `PROD-2` Require no root, jailbreak, or Xposed. On desktop, never modify
  Discord's own installation files.
- `PROD-3` Run plugins in QuickJS behind a typed `phoenix` API and an explicit
  permission model.
- `PROD-4` Offer themes and a font changer as first-class visual features, not
  as privileged plugins that bypass permissions.
- `PROD-5` Survive Phoenix updates by locating code from strings, shapes, and
  registry names. Never depend on a hardcoded address from one build.
- `PROD-6` Degrade per feature. A hook that cannot be found disables that
  feature and reports it in Settings; it does not crash the client.
- `PROD-7` Keep credentials, messages, and account data local. Never log,
  persist, or transmit them.
- `PROD-8` Remain a compliant EUPL-1.2 derivative of Sunbird, with notices and
  source published.
- `PROD-9` Differentiate on distribution and community: ship GumiCord's own
  site, a curated plugin and theme catalog, localized (Japanese-first) docs and
  support, and a faster release cadence than upstream. The moat is brand and
  network effects, not code parity.
- `PROD-10` Ship at least one signature capability that upstream Sunbird will
  structurally not merge, so GumiCord is visibly more than a rebrand. Lead
  feature: a font file installer (any `.ttf`/`.otf`/`.ttc`, not only installed
  families). Candidates: a deeper theme engine and a richer plugin API.
- `PROD-11` Be the best-supported client mod on at least one platform upstream
  deprioritizes. Lead candidate: macOS (Apple silicon); secondary: Linux.

## Differentiation

Upstream Sunbird is implementing the same feature set (plugins, themes, and now
the font changer), so code parity is not a moat. GumiCord differentiates on
three axes, in priority order:

1. **Distribution and community (`PROD-9`).** Own site, curated catalog,
   Japanese-first docs and support, polished onboarding, and a release cadence
   GumiCord controls. This is the primary moat because it compounds: users and
   plugin authors gather where the experience and support are best.
2. **Signature features (`PROD-10`).** One or two capabilities upstream will not
   take, so the product stands on its own. The font file installer is the lead
   because upstream deliberately chose installed-font substitution only; GumiCord
   can offer both.
3. **Platform leadership (`PROD-11`).** Own a platform end to end (macOS first)
   so "the best GumiCord experience" is concrete, not abstract.

The honest risk: a thin downstream fork that only tracks upstream is a
maintenance liability with no benefit. If GumiCord cannot sustain a signature
feature and a platform lead, the fallback is to contribute upstream rather than
carry a parallel fork. This decision is revisited at each roadmap milestone.

## Non-goals

- A Discord bot, self-bot, or account automation tool.
- A general-purpose browser or DOM. Phoenix is native; themes remap tokens and
  fonts replace text families.
- Arbitrary CSS injection. A `.theme.css` file is parsed as a small set of
  custom properties, not executed as a stylesheet.
- A plugin marketplace server. The site lives in a separate repository.
- Bypassing Discord's access gate or paid features for their own sake. The gate
  handling exists only to let a legitimate Phoenix install start.
- Mobile font changing in the first font-changer milestone. See `0005`.
- A pure downstream rebrand with no divergence. If GumiCord cannot ship
  `PROD-9` through `PROD-11`, reconsider the fork (see Differentiation).

## Product principles

- **Local first.** Settings, plugin storage, themes, and fonts live under
  GumiCord's home. Network access is opt-in per plugin and per host.
- **Typed boundaries.** Plugins see named events and opaque handles, not raw
  frame numbers or `"MESSAGE_CREATE"` strings.
- **Fail closed.** Missing hooks, unreadable fonts, malformed themes, and
  failed updates leave the stock client working.
- **No surprise updates.** Update checks are disabled until GumiCord has its
  own site. A launcher never downloads Sunbird assets.
- **Undo is a feature.** Every visual change has a reset. Unloading a plugin
  removes its hooks, settings, UI, and theme.
- **Evidence over vibes.** A feature is not done because it compiles. It is done
  when the named build and device confirm it.

## Platforms

| Platform | Architectures | How GumiCord loads | UI integration | Status |
|---|---|---|---|---|
| Android 9+ | arm64-v8a, armeabi-v7a | Patched split APK, `libplm.so` through a renamed `DT_NEEDED` | Phoenix UI-op bridge, host modules | Implemented, device verification pending |
| iOS | arm64 | Patched IPA, `libphoenix.dylib` in the app bundle | UI-op bridge, Foundation HTTP, bundled SQLite | Implemented, build and device verification pending |
| Windows | x86-64 | `GumiCordSetup.exe` installs a launcher that injects `phoenix.dll` | GPUI builders, native settings, HTTP vtables | Implemented, client verification pending |
| Linux | x86-64 | Installer script, `LD_PRELOAD=libphoenix.so` | GPUI builders, native settings, HTTP vtables | Implemented, no host verification yet |
| macOS | Apple silicon | Re-signed copy of Phoenix with `DYLD_INSERT_LIBRARIES` | GPUI/AppKit panels, native settings, HTTP vtables | Implemented, no host verification yet |

Android and iOS share `crates/runtime-mobile`. Windows, Linux, and macOS share
`crates/runtime-desktop` and `crates/ui-desktop`. `crates/runtime` and
`crates/sigs` are shared by all platforms.

## Terminology

| Term | Meaning |
|---|---|
| Phoenix | Discord's native Rust client, the host process GumiCord runs inside. |
| Loader | The native library Discord loads (`phoenix.dll`, `libphoenix.so`, `libphoenix.dylib`, `libplm.so`). Its constructor starts the runtime. |
| Runtime | The QuickJS engine, plugin registry, and shared `phoenix` API in `crates/runtime`. |
| Platform adapter | `crates/runtime-desktop` or `crates/runtime-mobile`, which implements the `Platform` trait. |
| Host module | A native Phoenix module reached through `phoenix.bridge` on mobile. |
| UI op | A typed mobile UI instruction batch sent through Phoenix's guest bridge. |
| Sig | A typed gateway hook point exposed as `phoenix.gateway.<name>`. |
| Feature | A named hook installation whose failure is recorded by `health`. |
| Theme | A `.theme.css` file that remaps GPUI scene colors at draw time. |
| Font changer | A native text-system substitution that renders UI text in a user font. |
| Home | GumiCord's data directory, for example `%LOCALAPPDATA%\DiscordPhoenix\gumicord` on Windows. |

## Success criteria

- A new user can install on each supported platform, open Discord through
  GumiCord, and reach Settings -> GumiCord.
- Plugins can be enabled, disabled, configured, installed, updated, and removed
  without restarting the client, and one broken plugin does not stop the rest.
- A theme applies and clears without a restart, and unloading its plugin
  restores Discord's colors.
- A user font applies to UI text, survives a restart, and resets to the stock
  font without editing files by hand.
- Emoji, icon glyphs, and text shaping keep working with a user font.
- No credential, invoke frame, dispatch frame, or private message reaches a log
  file, a spec, or a commit.
- A Phoenix update that breaks a locator produces a visible feature-health
  entry, not a crash loop.

## Open questions

- Which platforms get first-class verification in the next milestone? Windows
  is the current development host; Android needs an APK; macOS and Linux need
  hardware.
- Should the font changer ship as a built-in settings section or as a bundled
  plugin backed by a native API? The current spec chooses built-in, because
  font registration needs native text-system access and must work with plugins
  disabled.
- When GumiCord gets its own update site, what is the minimum trust chain for
  launcher and loader downloads? See `0007` and `0008`.

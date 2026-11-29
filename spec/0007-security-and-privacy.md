# Security and Privacy

Status: Active
Last updated: 2026-11-28
Applies to: every platform
Requirement prefix: SEC

## Problem

Gumicord runs inside an authenticated Discord client, loads third-party
JavaScript, downloads updates, and can change what the client sends. A mistake
can leak a session token, let a plugin act as the user, or ship a malicious
update. The security model has to be explicit and testable, not a set of
habits.

## Goals

- `SEC-1` Session credentials never reach a log, a file, a screenshot, a spec,
  or a commit.
- `SEC-2` A plugin can reach only the capabilities it declared, and the user
  can see those capabilities before enabling it.
- `SEC-3` Network destinations are checked by host, not by string prefix.
- `SEC-4` Updates are fetched over HTTPS and verified before use. With no site
  configured, updates fail closed.
- `SEC-5` Builds are signed with Gumicord's key, and Android updates install
  over each other without losing login.
- `SEC-6` The debug shell is off unless a developer turns it on, and it never
  listens beyond loopback.
- `SEC-7` Private user data is not collected, quoted, or committed.

## Credentials and logs

Phoenix's HTTP requests cross `GuestHost.invoke` with the user's `authorization`
header. Invoke frames, dispatch frames, and request headers are secret.

Rules:

- Never log, print, or save an invoke frame, a dispatch frame, or a request
  header.
- `crates/runtime-mobile/src/discord.rs` keeps session headers in memory only.
- `console.rs` scrubs `type: "secret"` settings from every console line. Any
  new credential-bearing setting must use that type.
- A plugin's error message may include a path, a plugin name, a status code,
  and a short reason. It must not include a header value or a request body.
- A capture that contains a token is deleted immediately. It is never attached
  to an issue, a spec, or a commit.

## Permissions

| Permission | Reach | Notes |
|---|---|---|
| `gateway` | Every gateway event, `phoenix.on`, `phoenix.hook`, `phoenix.stores` | The message cache is user data; do not export it. |
| `discord` | `phoenix.discord` requests and interceptors, as the user | Account-mutating calls are never used in tests. |
| `http` | `phoenix.fetch` to any host, plus images and links from any host | Host checks still apply to Discord-rendered URLs. |
| `messages` | Read and rewrite message and composer text | Treat as private user content. |
| `hooks` | `phoenix.bridge`, raw view tree, `gateway.onSend`, everything above | The widest capability. Show it plainly. |

Without `http`, a plugin may point Phoenix only at Discord hosts:
`discord.com`, `discordapp.com`, `discord.gg`, and `discordapp.net`. The host
check parses the authority and handles userinfo, backslashes, and mixed case.
It does not use a prefix match.

An update that widens permissions is refused until the user removes and
reinstalls the plugin. A plugin page lists every declared permission with a
plain-language summary.

## Updates and signing

- `crates/runtime/src/update.rs` has an empty `SITE` today. Every update check
  fails closed, and a launcher never downloads Sunbird assets.
- When a site exists, `version.json` is fetched over HTTPS. The loader version,
  plugin CRCs, and launcher CRCs are compared before anything is replaced.
- A downloaded asset whose checksum does not match is rejected.
- Android APKs from the patcher CLI, the site, and the in-app updater are
  signed with `crates/patcher/keys/`, v3 only, with the rotation proof from the
  old Valenced test key so builds install over each other without losing login.
- Never add the old private key to the repository. Read `keys/README.md` before
  touching signing.
- The macOS copy is ad-hoc signed after `DYLD_INSERT_LIBRARIES` is written into
  its `Info.plist`. The original app is untouched.

## Debug shell

- Listens on `127.0.0.1:4242`, never a public interface.
- Off by default on Android. On desktop it starts when DevTools first opens or
  when `GUMICORD_DEVTOOLS` is set.
- `/eval` runs JavaScript with the Discord session. Treat the shell as a
  credential.
- Leave it off outside development. Do not expose it through a tunnel, a
  reverse proxy, or a shared machine.

## Privacy

Screenshots and logs from owners' phones show private chats, emails, and
account identifiers. They are never quoted in commits or replies, never
committed, and deleted after use.

Rules:

- A spec or issue uses a description, not a screenshot, when a description is
  enough.
- Redact names, avatars, channel names, message content, and server names.
- Do not collect analytics or telemetry. Gumicord has no server to send them
  to.
- Plugin storage stays in `home/storage`. It is not uploaded.
- `phoenix.stores` is read-only and limited to 10000 rows per query. It never
  writes Phoenix's cache.

## Testing against real accounts

- Never send account-mutating requests (friend adds, settings PATCHes, guild
  joins) to test something.
- Test `phoenix.discord` writes against paths that return 404.
- Never inject fake messages into real channels.
- Use a test account or the stand-in for gateway and HTTP work.
- A device test that needs a real session uses read-only requests and is
  described in the spec without account data.

## Threat model

| Threat | Path | Control |
|---|---|---|
| Malicious plugin reads a token | `phoenix.discord`, `bridge`, raw frames | Permission gate, no raw headers in the API, secret redaction, code review of bundled plugins |
| Malicious plugin exfiltrates messages | `fetch`, `discord`, `messages` | `http` and `messages` permissions, host checks, user-visible permission list |
| Compromised update asset | Launcher or plugin update | HTTPS, version and CRC checks, signing, fail closed without a site |
| Malformed font crashes the client | Font file | Size cap, sfnt bounds checks, no panics, stock font fallback |
| Theme file reads local data | `.theme.css` | Custom-property parser only, no `url()`, no file access |
| Debug shell exposed | Loopback HTTP | Off by default, loopback bind, token check, development only |
| Token in a log or commit | Console, crash report, spec | Redaction, review, secret scan, delete captures |
| Wrong signing key | APK update | v3 signing, rotation proof, keys README, never commit private keys |

## Acceptance criteria

- `AC-SEC-1` A plugin without `discord` cannot make a request as the user, and
  the member is absent or throws.
- `AC-SEC-2` A `type: "secret"` value never appears in the plugin's console
  output or in Settings after saving.
- `AC-SEC-3` A URL with userinfo, a backslash, or mixed case cannot bypass the
  Discord host allowlist.
- `AC-SEC-4` With `SITE` empty, every update check returns a clear "no update
  site configured" result and downloads nothing.
- `AC-SEC-5` A checksum mismatch aborts an update and leaves the installed
  copy intact.
- `AC-SEC-6` The debug shell is not reachable when disabled, and only on
  loopback when enabled.
- `AC-SEC-7` No spec, commit, or issue in the repository contains a token,
  invoke frame, dispatch frame, or private message.
- `AC-SEC-8` A malformed font or theme does not panic the process.

## Test plan

### Host tests

- `permissions::url_hosts` and `url_host` against userinfo, backslashes, ports,
  mixed case, and non-HTTP schemes.
- `Permissions::fetch`, `host`, `image`, and `widened`.
- Secret redaction in `console.rs`.
- Update checksum and version comparison.
- Font and theme parsers with truncated and hostile input.

### Build checks

- Secret scan of the working tree and history before a release.
- `sigscan check` against the installed build.
- Signing verification with `apksigner verify --print-certs`.

### Manual checks

- Enable the debug shell, confirm it is loopback-only, disable it.
- Install a plugin that asks for `discord`, confirm the permission list and
  refusal on a widened update.
- Delete any capture that contains account data.

## Open questions

- Should Gumicord publish a security policy and a private reporting address?
- Should plugin storage be encrypted at rest, or is OS file permissions enough?
- How should a future site pin the signing key across loader updates?
- Should the debug shell require a per-session token even on loopback?

## Implementation map

| Path | Role |
|---|---|
| `crates/runtime/src/permissions.rs` | Permission parsing, host checks, widening. |
| `crates/runtime/src/console.rs` | Secret redaction. |
| `crates/runtime/src/update.rs` | Update site, version, CRC, fail-closed behavior. |
| `crates/runtime-mobile/src/discord.rs` | Session requests without persisted headers. |
| `crates/runtime/src/remote.rs` | Loopback debug shell. |
| `crates/patcher/keys/` | Signing keys and rotation proof. |
| `crates/patcher/src/` | APK signing and verification. |

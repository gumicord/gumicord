# GumiCord Specifications

Status: Active
Last updated: 2026-11-28

This folder is the source of truth for what GumiCord does, why it does it, and
how a change is proven. Code follows the specs here, not the other way around.
If implementation and spec disagree, either the code is wrong or the spec needs
an explicit change. Silent drift is a bug.

`AGENTS.md` remains the operational map: build commands, host internals, code
style, and privacy rules. The specs here define behavior and acceptance, and
link to `AGENTS.md` for the mechanics.

## How to use this folder

1. Find the spec that owns the behavior.
2. Add or change a requirement with a stable ID before writing code.
3. Implement the smallest change that satisfies the requirement.
4. Add the tests or manual evidence the spec asks for.
5. Update the status and the evidence line in the same change.

A change that spans several areas updates each affected spec. A new feature
gets a new numbered spec, not a section bolted onto an unrelated one.

## Status legend

| Status | Meaning |
|---|---|
| Draft | Proposed. Not agreed, no implementation commitment. |
| Accepted | Agreed and ready to implement. |
| Implemented | Code exists and host tests pass, but the target build or device has not confirmed it. |
| Verified | Confirmed on the named platform and Phoenix build, with evidence recorded. |
| Deferred | Intentionally not in the current milestone. |
| Unsupported | Cannot work on the named platform or build without a different approach. |

"Verified" always names the platform and build. A clean build is not
verification. A host test is not device verification.

## Spec index

| Spec | Area | Status |
|---|---|---|
| [0001-product.md](0001-product.md) | Goals, users, platforms, terminology | Active |
| [0002-architecture.md](0002-architecture.md) | Components, startup, data flow, trust boundaries | Active |
| [0003-plugin-runtime.md](0003-plugin-runtime.md) | Plugin format, lifecycle, permissions, settings, hooks | Implemented |
| [0004-theme-system.md](0004-theme-system.md) | `.theme.css` parsing and render-time recoloring | Implemented |
| [0005-font-changer.md](0005-font-changer.md) | User font selection and UI font replacement | Implemented |
| [0006-settings-and-onboarding.md](0006-settings-and-onboarding.md) | Settings pages, modals, first-run flow | Implemented |
| [0007-security-and-privacy.md](0007-security-and-privacy.md) | Credentials, permissions, signing, update trust | Active |
| [0008-build-test-release.md](0008-build-test-release.md) | Build matrix, tests, verification, release gates | Active |
| [0009-roadmap.md](0009-roadmap.md) | Milestones and current status | Active |
| [0010-release-and-patches.md](0010-release-and-patches.md) | GitHub Actions patch release and artifacts | Draft |
| [design/font-changer-windows.md](design/font-changer-windows.md) | DirectWrite hook design notes | Draft |
| [design/font-changer-tasks.md](design/font-changer-tasks.md) | Font changer implementation checklist | Draft |
| [design/font-changer-macos-linux.md](design/font-changer-macos-linux.md) | macOS/Linux font changer design | Draft |

## Requirement IDs

Requirements use a short area prefix and a number that never changes:

- `PROD-` product goals and platform promises
- `ARCH-` architecture and lifecycle
- `PLUG-` plugin runtime
- `THEME-` theme system
- `FONT-` font changer
- `UI-` settings and onboarding
- `SEC-` security and privacy
- `BUILD-` build, test, and release

Acceptance criteria use `AC-` plus the same area, for example `AC-FONT-3`.
Tests and pull requests should name the IDs they cover.

## Change process

1. **Propose.** Add a `Draft` spec or a `Draft` requirement. State the user
   problem, the behavior, and what is out of scope.
2. **Accept.** Move the spec to `Accepted` when the product decision is made.
   Record alternatives that were rejected and why, if the choice is not obvious.
3. **Implement.** Keep the change behind a named feature where the platform can
   fail independently. Record the feature in `health` so a missing hook shows in
   Settings instead of crashing.
4. **Verify.** Run the checks in `0008-build-test-release.md`, then test on the
   named device or build. Record the evidence in the spec's verification table.
5. **Close.** Move to `Verified` only with evidence. If verification fails,
   leave the spec `Implemented` and add the failure to open questions.

## What counts as evidence

- Host test name and command output.
- `sigscan check` result against a named Phoenix build.
- `adb logcat -s phoenix` excerpt with the success line and no `error[E`,
  `error:`, or panic lines.
- A screenshot or a UI dump, described without private content.
- A before/after observation in the running client, with the build number.

Never paste tokens, invoke frames, dispatch frames, private messages, email
addresses, or account identifiers into a spec. Delete captures after use.

## Template

Copy [TEMPLATE.md](TEMPLATE.md) for a new spec. Keep the status line and the
verification table. Delete sections that do not apply rather than leaving
empty headings.

## Ownership

The specs describe the current product, not a historical plan. When a feature
is removed, delete or mark its spec `Unsupported` with the reason. When a
platform is dropped, update `0001-product.md` and the roadmap in the same
change.

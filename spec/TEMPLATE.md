# <Area>

Status: Draft
Last updated: YYYY-MM-DD
Applies to: <platforms and Phoenix builds>
Requirement prefix: <AREA>

## Problem

What user problem this solves, in two or three sentences. State who has the
problem and what they do today.

## Goals

- `AREA-1` A single, testable behavior.
- `AREA-2` Another behavior.

## Non-goals

- What this spec deliberately does not cover.
- The next spec that might cover it, if known.

## Behavior

Describe the user-visible behavior, inputs, outputs, defaults, and errors.
Prefer tables for state and precedence. Name the exact settings, files, and API
members involved.

## Design

How the behavior is implemented. Keep build-specific addresses and offsets out
of this section; put them in `design/` with the Phoenix build named. Link to the
design note.

## Failure modes

| Condition | What the user sees | What the system does |
|---|---|---|
| | | |

## Security and privacy

What untrusted input reaches this area, what it can reach, and what is logged
or persisted. Link to `0007-security-and-privacy.md`.

## Acceptance criteria

- `AC-AREA-1` Given <state>, when <action>, then <observable result>.
- `AC-AREA-2` ...

## Test plan

### Host tests

- Unit tests for parsing, state, and errors.
- Integration tests with the stand-in where possible.

### Build and locator checks

- `sigscan check` against the named Phoenix build.
- Clippy on every affected target.

### Device or client checks

- Exact steps, expected log lines, and the build number.
- What must not appear in the logs.

## Verification

| Date | Platform | Phoenix build | Result | Evidence |
|---|---|---|---|---|
| | | | | |

## Open questions

- Question, owner, and what would settle it.

## Implementation map

| Path | Role |
|---|---|
| | |

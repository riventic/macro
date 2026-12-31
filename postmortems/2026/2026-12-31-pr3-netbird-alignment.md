---
pr: 3
title: "fix(auth): center the NetBird hint under the sign-in button"
date: 2026-12-31
area: "auth"
crates: []
paths:
  - "apps/web/src/features/auth/components/login-picker.tsx"
  - "riventic/mobile/build.sh"
severity: user-facing
source: written
---

# fix(auth): center the NetBird hint under the sign-in button

[#3](https://github.com/riventic/macro/pull/3).

## Symptom

The NetBird hint sat to the left of the sign-in button label.

## Root cause

The hint inherited left alignment from the form inside the centered login card.

## Fix

Center the hint and balance wrapped lines. Keep form controls left-aligned.

## How it was found

A user reported the misalignment on the sign-in screen.

## Prevention

Compare each line’s midpoint with the button midpoint at phone and desktop widths.
Use a browser for this layout check because a unit test cannot measure rendered text.

## Mobile check

The Linux runner failed while checking the iOS configuration. The build script
queried a macOS temporary directory before the test could capture the configuration.
Only query it on macOS. The existing mobile check exercises all three targets on Linux.

## Prior art

None found.

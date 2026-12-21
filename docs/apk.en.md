# Android, Windows, and Linux App Plan

[Bahasa Indonesia](apk.md) | **English**

Status: a local Tauri prototype exists in `app/` (see
`docs/tauri-prototipe.en.md`); signed Android/Windows/Linux releases are
still a plan. The prototype reuses `bells725-core` as-is.

The public distribution target is a sterile Android APK, Windows
EXE/MSI, and Linux package: no embedded server address, credentials,
organization logo, signature theme, or user data. At first setup, the
user chooses local/offline mode or enters the address of a
private/internal service they manage themselves, then signs in with
their account. That service sits in front of the database; the public
client never accesses a raw database directly.

## Path options

1. **Rust core + thin native shell** (recommended long-term):
   `bells725-core` compiled as an Android library (targets
   `aarch64-linux-android` and friends), bridged with UniFFI or a thin
   JNI layer, Kotlin/Jetpack Compose interface. Solver and model stay a
   single source of truth shared with the CLI.
2. **Tauri mobile / webview**: a web interface over the same Rust core.
   The local desktop prototype has already proven the grid,
   tap-to-move/drag, on-device solver, and offline drafts; size and
   low-end Android webview behavior still must be tested before a final
   decision.
3. **Flutter + FFI**: only sensible if the team already uses Flutter;
   a manual FFI bridge is more work than UniFFI.

The decision is made after the schedule-display prototype is judged on a
real device; this foundation does not lock in a choice.

## Non-negotiable requirements

- **Offline-first**: master data stored locally (canonical JSON file in
  app storage); the solver runs on-device; synchronization follows
  `docs/sinkronisasi.en.md` and is not a precondition for using the app.
- **No secrets in the APK**: no embedded tokens, client secrets, or API
  keys. OAuth uses PKCE, with the refresh token in the Android
  Keystore.
- **Signing key** (release keystore) stored outside the repository,
  backed up encrypted, and never shared over chat.
- **Minimal permissions**: no permission a feature does not need; file
  access through the system file picker, not broad storage permission.
- **Dummy data only** in the repository and screenshots; real data only
  on the owner's device and its synchronization copies.
- Size and speed tested on low-end devices: the solver is bounded by
  nodes and time, cancellable via a cooperative token, reports progress
  periodically, heavy work stays off the UI thread, and partial results
  are never shown as a finished schedule.

## Sensible next steps

1. Read-only prototype: show the `725bells demo` result as a table per
   class group/teacher from JSON.
2. UniFFI bridge for `validasi` and `selesaikan`, tested on a device.
3. Simple master-data editor (days/slots/teachers/allocations/rules)
   with live validation from the core.
4. Synchronization per the design, after a security audit of the OAuth
   path.

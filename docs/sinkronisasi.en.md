# Safe Excel / Google Sheets Synchronization Design

[Bahasa Indonesia](sinkronisasi.md) | **English**

Status: **design + tested planner types/functions**
(`bells725-core::sinkron`). There is no account connection, networking,
or credential of any kind in this repository yet. This document is the
set of requirements the next implementation must meet.

## Master data vs. finished version

- **Master data** is the single source of truth: the schedule model
  (canonical JSON) edited through the app/CLI.
- **The finished Excel file** is a one-way export for others to read or
  print. It is never read back as master data without an explicit import
  process that shows a diff and asks for approval.
- A remote spreadsheet (Google Sheets) is treated the same way: a mirror
  of the master data, not a free-editing place that silently wins. If
  editing in Sheets is genuinely wanted, it comes in through the
  download → diff → approval path.

## Authentication and tokens

- OAuth 2.0 on the **data owner's account** (not a shared account, not
  an entrusted password), authorization-code + PKCE flow for
  desktop/phone apps; no client secret embedded in the binary/APK.
- Narrowest possible scope: start with
  `https://www.googleapis.com/auth/drive.file` (only files this app
  created/opened). The broader
  `https://www.googleapis.com/auth/spreadsheets` scope only if opening
  pre-existing spreadsheets is truly necessary, and that decision is
  recorded. See `scope_minimal()` in the code.
- Short-lived access tokens; refresh tokens stored in the operating
  system's secure storage (keychain/keystore) or a secret vault —
  **never** in the repository, plain-text config files, chat, logs, or
  the audit log.
- Tokens are not printed for debugging; network error messages are
  scrubbed of the `Authorization` header before being shown or stored.
- Revoking access must be easy: one action deletes the local token and
  directs the owner to revoke permission in their account.

## Versions, hashes, and conflict detection

- Every document version is identified by a `VersiDokumen`: a SHA-256
  hash over the canonical content, plus the remote service's ETag
  and/or revision when available.
- Synchronization is planned **three-way** against a base version (the
  last version both sides agreed on), via the pure function
  `rencanakan()`:
  - identical content → unchanged;
  - only local changed → upload;
  - only remote changed → download;
  - both changed differently → **conflict: stop**, show the diff, a
    human decides; never silently overwrite;
  - no base and content differs → needs review; the direction is not
    guessed.
- Writes use optimistic concurrency: upload only if the remote
  ETag/revision is still what it was when read (`wajib_etag_cocok`); if
  it changed midway, abort and re-plan.
- After writing, read back the version marker and verify the hash
  before declaring success; the new base is stored only after
  verification.

## Dry-run, diff, and approval

- The default is always **dry-run**: show the plan and `ringkas_diff()`
  (entities added/removed/changed) before any writing happens.
- Conflicts and no-base states always need human confirmation.
- A finished-Excel export writes a new file/version, rather than
  overwriting a file currently being shared without a version marker in
  its name/content.

## Secret-free audit log

- Every synchronization records an `EntriAudit`: time, actor, action,
  before/after hashes, result. The type deliberately has no token field.
- `samarkan()` masks secret-smelling keys (`token`, `secret`,
  `password`, `authorization`, `kunci`, `credential`) to `***` before a
  log line is written, as a second fence.
- The audit log does not contain the full schedule content; hashes are
  enough to trace.

## Not yet built

The HTTP/OAuth client, Sheets cell mapping, and `.xlsx` generator do not
exist yet. Suggested order: (1) the existing flat CSV export as a manual
bridge, (2) whole-file upload/download with the three-way plan above,
(3) cell mapping only if a real need proves it. Each step's dependency
licenses are audited before anything is added; the current foundation
has no external dependencies.

# Juno Build Progress

## Task 0 — M1 Re-verification (2026-12-19)

**What works:**
- Audited M1 against `docs/SPEC.md` §27 and the M1 rows of `docs/planning/PLAN.md`.
- Fixed job cancellation race (`spawn_supervised` registers `RunHandle` before SQLite insert/event publish) and added terminal-state guard to `BackgroundJobRunner::update_status`.
- Redacted panic hook stderr output in `src-tauri/src/logging.rs` (stopped forwarding raw `PanicHookInfo` to `default_hook`).
- Hardened atomic export writes in `src-tauri/src/commands/storage.rs` using unique temp filenames with `create_new(true)`, explicit IO error propagation, and Unix parent-dir `sync_all`.
- Serialized `updateSettings` saves and sequence-gated `refreshOperationalState` and `SecuritySection` fetches to eliminate stale overwrites.
- Prevented empty intermediate `<input type="time">` edits in `NotificationsSection` from flashing validation errors.
- Fixed cross-dialog focus restoration in `useDialogFocus`, added combobox/listbox ARIA wiring (`role="combobox"`, `aria-controls`, `aria-activedescendant`) and arrow/Enter/Escape navigation to `CommandLauncher` and `GlobalSearchModal`, added screen-reader unread/count labels to `TopBar` and `NotificationDrawer`, and aligned `RightPanel` pending approvals count with `overview.pending_approvals`.
- Verified WCAG AA contrast (≥ 4.5:1) across all foreground/background token pairs in both Dark and Light themes (`0` failing pairs).

**What's tested:**
- Frontend: `npm run lint`, `npm run typecheck`, `npm run test` (`16/16`), `npm run build`.
- Rust (native macOS arm64): `cargo fmt --all -- --check`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo test --workspace` (`13` foundation + `17` security remediation + `4` shell unit tests).

**Remaining limitations:**
- Same M1 OS/hardware limits documented in `README.md` (interactive TCC prompts, `LaunchAgent` registration, native `NSSavePanel`, physical `Fn` key, live audio).
- `gh` CLI is not authenticated yet; GitHub Actions checks require authenticating `gh` or pushing with a git credential.

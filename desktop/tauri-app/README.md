# desktop/tauri-app (`ravel-tauri-app`)

The Tauri 2 desktop shell: window/menu/lifecycle, capability configuration,
and command registration delegating to `app-services` (PLAN §16). **No
business logic lives here.** This is the only crate allowed to depend on
Tauri (enforced by `scripts/check_boundaries.py` + CI).

## Commands (typed IPC, PLAN ADR-0012)

| Command | Delegates to | Notes |
|---|---|---|
| `ping` | `AppServices::ping` | Liveness + API/app/schema versions; startup probe |
| `create_project` | `AppServices::create_project` | `{dir, name}` → migrated, persisted project |
| `open_project` | `AppServices::open_project` | `{dir}` → project DTO |
| `current_project` / `close_project` | same-named services | `NOT_FOUND` error DTO when none open |
| `get_workspace_layout` / `set_workspace_layout` | layout services | size-capped JSON object (App. J.2) |
| `pick_project_dir` | dialog plugin (Rust side) | native folder picker; `null` on cancel |

Errors cross IPC as `ApiError` (`code`/`message`/`retryable`/`hint`,
PLAN App. B.4) — never raw Rust panics or strings.

## Security surface

- `capabilities/default.json`: `core:default` + `dialog:allow-open` only.
  No shell execution, no fs-write capability for the WebView (App. J.4).
- CSP in `tauri.conf.json` is the App. J.4 policy verbatim; relaxing it
  requires an ADR.
- `RAVEL_CONFIG` env var may point at a TOML config file (see
  `app-core::AppSettings`); invalid files fall back to defaults with a
  stderr line at startup.

## Building

Needs platform WebView dev libraries (Linux: WebKitGTK 4.1 + GTK3 — see
`docs/architecture/compatibility-matrix.md`). This crate is excluded from
Cargo `default-members` for machines without them; CI builds it on
Linux/Windows/macOS. Frontend lives in `../../frontend` (Vite + Lit).

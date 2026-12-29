//! RAVEL desktop shell — thin Tauri 2 translation layer over `app-services`.
//!
//! PLAN §16: this crate owns windows/menus/dialogs/lifecycle and command
//! registration only. **No business logic lives here** — every command
//! delegates to `app-services`, which is also the facade the MCP server
//! (PHASE-08) and AI tools (PHASE-09) will use. This is the ONLY crate in
//! the workspace allowed to depend on Tauri (enforced by
//! `scripts/check_boundaries.py` + CI).

use app_services::{
    AppServices, CreateProjectRequest, DisassembleRequest, DisassemblyDto, ImageDetailDto,
    ImageSummaryDto, ImportBinaryRequest, ImportedImageDto, OpenProjectRequest, PingResponse,
    ProjectDto, SetWorkspaceLayoutRequest,
};
use shared_types::{ApiError, RavelError};
use std::sync::Mutex;
use tauri::State;

/// Lock helper: a poisoned mutex means a previous command panicked while
/// holding state — surface a typed INTERNAL error, never unwrap.
fn lock<'a>(
    state: &'a State<'_, AppState>,
) -> Result<std::sync::MutexGuard<'a, AppServices>, ApiError> {
    state.0.lock().map_err(|_| {
        ApiError::from(RavelError::Internal {
            bug: "app-services state mutex poisoned".into(),
        })
    })
}

/// Shared application state (serialises all service access; services are
/// short synchronous SQLite transactions and must never run on the async
/// runtime — ADR-0004).
pub struct AppState(Mutex<AppServices>);

/// Liveness/version probe (see `app-services::PingResponse`). Works with no
/// project open; the shell calls it on startup to render real status.
#[tauri::command]
fn ping(state: State<'_, AppState>) -> Result<PingResponse, ApiError> {
    Ok(lock(&state)?.ping())
}

/// Create a new project in an analyst-chosen directory (migrated + persisted).
#[tauri::command]
fn create_project(
    state: State<'_, AppState>,
    request: CreateProjectRequest,
) -> Result<ProjectDto, ApiError> {
    lock(&state)?.create_project(request)
}

/// Open an existing project directory.
#[tauri::command]
fn open_project(
    state: State<'_, AppState>,
    request: OpenProjectRequest,
) -> Result<ProjectDto, ApiError> {
    lock(&state)?.open_project(request)
}

/// Current project DTO, or NOT_FOUND when none is open.
#[tauri::command]
fn current_project(state: State<'_, AppState>) -> Result<ProjectDto, ApiError> {
    lock(&state)?.current_project()
}

/// Close the current project (if any). Returns whether one was open.
#[tauri::command]
fn close_project(state: State<'_, AppState>) -> Result<bool, ApiError> {
    Ok(lock(&state)?.close_project())
}

/// Stored workspace layout JSON for the open project, if any.
#[tauri::command]
fn get_workspace_layout(
    state: State<'_, AppState>,
) -> Result<Option<String>, ApiError> {
    lock(&state)?.workspace_layout()
}

/// Persist workspace layout JSON (size-capped, object-only; see app-services).
#[tauri::command]
fn set_workspace_layout(
    state: State<'_, AppState>,
    request: SetWorkspaceLayoutRequest,
) -> Result<(), ApiError> {
    lock(&state)?.set_workspace_layout(request)
}

/// Native folder picker for create/open dialogs. Returns the chosen path,
/// or `None` when the analyst cancels. This is the only filesystem-adjacent
/// capability the shell exposes (PLAN App. J.4: dialog scoped to
/// user-chosen paths; no shell/fs-write capability is granted to the WebView).
#[tauri::command]
fn pick_project_dir(app: tauri::AppHandle) -> Result<Option<String>, ApiError> {
    use tauri_plugin_dialog::DialogExt;
    let picked = app.dialog().blocking_pick_folder();
    match picked {
        None => Ok(None),
        Some(path) => path
            .into_path()
            .map(|p| Some(p.to_string_lossy().into_owned()))
            .map_err(|e| {
                ApiError::from(RavelError::Internal {
                    bug: format!("dialog returned a non-filesystem path: {e}"),
                })
            }),
    }
}

/// Import a binary file into the open project (bounded, never executed).
#[tauri::command]
fn import_binary(
    state: State<'_, AppState>,
    request: ImportBinaryRequest,
) -> Result<Vec<ImportedImageDto>, ApiError> {
    lock(&state)?.import_binary(request)
}

/// Image summaries for the open project.
#[tauri::command]
fn list_images(state: State<'_, AppState>) -> Result<Vec<ImageSummaryDto>, ApiError> {
    lock(&state)?.list_images()
}

/// Bounded detail (sections + first symbol/string pages) for one image.
#[tauri::command]
fn image_detail(
    state: State<'_, AppState>,
    image_id: String,
) -> Result<ImageDetailDto, ApiError> {
    lock(&state)?.image_detail(&image_id)
}

/// Disassemble one image (recursive traversal primary; linear available).
#[tauri::command]
fn disassemble(
    state: State<'_, AppState>,
    request: DisassembleRequest,
) -> Result<DisassemblyDto, ApiError> {
    lock(&state)?.disassemble(request)
}

/// Native file picker for binary import; `None` on cancel.
#[tauri::command]
fn pick_binary_file(app: tauri::AppHandle) -> Result<Option<String>, ApiError> {
    use tauri_plugin_dialog::DialogExt;
    let picked = app.dialog().blocking_pick_file();
    match picked {
        None => Ok(None),
        Some(path) => path
            .into_path()
            .map(|p| Some(p.to_string_lossy().into_owned()))
            .map_err(|e| {
                ApiError::from(RavelError::Internal {
                    bug: format!("dialog returned a non-filesystem path: {e}"),
                })
            }),
    }
}

/// Application configuration is loaded by the binary entrypoint
/// (`src/main.rs`) and handed to `app-services` here so tests/embedders can
/// inject their own.
#[allow(clippy::expect_used)] // Tauri entrypoint: no recovery possible past this point.
pub fn run_with_services(services: AppServices) {
    telemetry::init_tracing();
    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .manage(AppState(Mutex::new(services)))
        .invoke_handler(tauri::generate_handler![
            ping,
            create_project,
            open_project,
            current_project,
            close_project,
            get_workspace_layout,
            set_workspace_layout,
            pick_project_dir,
            import_binary,
            list_images,
            image_detail,
            pick_binary_file,
            disassemble
        ])
        .run(tauri::generate_context!())
        .expect("error while running RAVEL desktop shell");
}

/// Default entrypoint used by `src/main.rs`.
pub fn run() {
    run_with_services(AppServices::new());
}

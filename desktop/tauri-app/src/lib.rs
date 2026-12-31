//! RAVEL desktop shell — thin Tauri 2 translation layer over `app-services`.
//!
//! PLAN §16: this crate owns windows/menus/dialogs/lifecycle and command
//! registration only. **No business logic lives here** — every command
//! delegates to `app-services`, which is also the facade the MCP server
//! (PHASE-08) and AI tools (PHASE-09) will use. This is the ONLY crate in
//! the workspace allowed to depend on Tauri (enforced by
//! `scripts/check_boundaries.py` + CI).

use app_services::{
    AppServices, CaseBundlePreviewDto, CaseBundlePreviewRequest, CreateProjectRequest,
    DisassembleRequest, DisassemblyDto, ImageBytesWindowDto, ImageBytesWindowRequest,
    ImageDetailDto, ImageSummaryDto, ImportBinaryRequest,
    ImportedImageDto, OnboardingStatusDto, OpenProjectRequest, PingResponse, ProjectDto,
    AnnotationDto, CallGraphDto, ConvertedCodeDto, ConvertedProgramDto, FunctionCandidateDto,
    JobDto, PseudocodeDto, XrefListDto,
    ReleaseStatusDto, SetWorkspaceLayoutRequest,
};
use ai_agents::Investigation;
use mcp_protocol::{JsonRpcRequest, JsonRpcResponse, PermissionTier};
use mcp_server::McpServer;
use shared_types::{ApiError, RavelError};
use std::sync::Mutex;
use tauri::{Manager, State};

/// Lock helper: a poisoned mutex means a previous command panicked while
/// holding state — surface a typed INTERNAL error, never unwrap.
fn lock<'a>(
    state: &'a State<'_, AppState>,
) -> Result<std::sync::MutexGuard<'a, McpServer<AppServices>>, ApiError> {
    state.0.lock().map_err(|_| {
        ApiError::from(RavelError::Internal {
            bug: "application state mutex poisoned".into(),
        })
    })
}

/// Shared application state (serialises all service access; services are
/// short synchronous SQLite transactions and must never run on the async
/// runtime — ADR-0004).
pub struct AppState(Mutex<McpServer<AppServices>>);

/// Liveness/version probe (see `app-services::PingResponse`). Works with no
/// project open; the shell calls it on startup to render real status.
#[tauri::command]
fn ping(state: State<'_, AppState>) -> Result<PingResponse, ApiError> {
    Ok(lock(&state)?.backend_mut().ping())
}

/// Release evidence snapshot. The service reports unavailable gates until a
/// verified artifact/signing pipeline is injected.
#[tauri::command]
fn release_status(state: State<'_, AppState>) -> Result<ReleaseStatusDto, ApiError> {
    Ok(lock(&state)?.backend_mut().release_status())
}

/// First-run capability snapshot from the service facade.
#[tauri::command]
fn onboarding_status(state: State<'_, AppState>) -> Result<OnboardingStatusDto, ApiError> {
    Ok(lock(&state)?.backend_mut().onboarding_status())
}

/// Validate a case-bundle preview in memory; this command persists nothing.
#[tauri::command]
fn case_bundle_preview(
    state: State<'_, AppState>,
    request: CaseBundlePreviewRequest,
) -> Result<CaseBundlePreviewDto, ApiError> {
    lock(&state)?.backend_mut().case_bundle_preview(&request)
}

/// Save a verified case bundle under the open project's exports/cases/.
#[tauri::command]
fn save_case_bundle(
    state: State<'_, AppState>,
    request: CaseBundlePreviewRequest,
) -> Result<CaseBundlePreviewDto, ApiError> {
    lock(&state)?.backend_mut().save_case_bundle(&request)
}

/// Bounded byte window by RVA for the hex viewer.
#[tauri::command]
fn image_bytes_window(
    state: State<'_, AppState>,
    request: ImageBytesWindowRequest,
) -> Result<ImageBytesWindowDto, ApiError> {
    lock(&state)?.backend_mut().image_bytes_window(&request)
}

/// Bounded static intelligence scan over one image's real facts.
#[tauri::command]
fn image_intelligence(
    state: State<'_, AppState>,
    image_id: String,
) -> Result<binary_intelligence::IntelligenceReport, ApiError> {
    lock(&state)?.backend_mut().image_intelligence(&image_id)
}

/// Structural diff between two images' candidate functions.
#[tauri::command]
fn image_diff(
    state: State<'_, AppState>,
    left_image_id: String,
    right_image_id: String,
) -> Result<binary_diff::DiffReport, ApiError> {
    lock(&state)?.backend_mut().image_diff(&left_image_id, &right_image_id)
}

/// Experimental native pseudocode for one known function candidate.
#[tauri::command]
fn image_pseudocode(
    state: State<'_, AppState>,
    image_id: String,
    entry_rva: String,
) -> Result<PseudocodeDto, ApiError> {
    lock(&state)?.backend_mut().image_pseudocode(&image_id, &entry_rva)
}

/// Convert one known function candidate to a target language (experimental).
#[tauri::command]
fn convert_pseudocode(
    state: State<'_, AppState>,
    image_id: String,
    entry_rva: String,
    language: String,
) -> Result<ConvertedCodeDto, ApiError> {
    lock(&state)?.backend_mut().image_convert_code(&image_id, &entry_rva, &language)
}

/// Convert all known function candidates to a target language (experimental).
#[tauri::command]
fn convert_all_code(
    state: State<'_, AppState>,
    image_id: String,
    language: String,
    max_functions: Option<u64>,
) -> Result<ConvertedProgramDto, ApiError> {
    lock(&state)?.backend_mut().image_convert_all(&image_id, &language, max_functions)
}

/// Stored function candidates for one image (PLAN-2 P2-02).
#[tauri::command]
fn image_functions(
    state: State<'_, AppState>,
    image_id: String,
) -> Result<Vec<FunctionCandidateDto>, ApiError> {
    lock(&state)?.backend_mut().image_functions(&image_id)
}

/// Cross-references pointing at one target RVA (PLAN-2 P2-02).
#[tauri::command]
fn image_xrefs(
    state: State<'_, AppState>,
    image_id: String,
    target_rva: String,
) -> Result<XrefListDto, ApiError> {
    lock(&state)?.backend_mut().image_xrefs(&image_id, &target_rva)
}

/// Analyst annotations for one image, optionally filtered by RVA.
#[tauri::command]
fn image_annotations(
    state: State<'_, AppState>,
    image_id: String,
    rva: Option<String>,
) -> Result<Vec<AnnotationDto>, ApiError> {
    lock(&state)?.backend_mut().image_annotations(&image_id, rva.as_deref())
}

/// Persist one analyst annotation (comment, note, or bookmark).
#[tauri::command]
fn add_annotation(
    state: State<'_, AppState>,
    image_id: String,
    rva: String,
    kind: String,
    body: String,
) -> Result<AnnotationDto, ApiError> {
    lock(&state)?.backend_mut().add_annotation(&image_id, &rva, &kind, &body)
}

/// Call graph over stored function candidates (PLAN-2 P2-02).
#[tauri::command]
fn image_call_graph(
    state: State<'_, AppState>,
    image_id: String,
) -> Result<CallGraphDto, ApiError> {
    lock(&state)?.backend_mut().image_call_graph(&image_id)
}

/// Start a streaming disassembly job on a worker thread (PLAN-2 P2-06).
#[tauri::command]
fn start_disassembly_job(
    app: tauri::AppHandle,
    state: State<'_, AppState>,
    image_id: String,
    mode: String,
) -> Result<String, ApiError> {
    let job_id = lock(&state)?.backend_mut().create_disassembly_job(&image_id, &mode)?;
    let job_for_thread = job_id.clone();
    std::thread::spawn(move || {
        let app_state = app.state::<AppState>();
        let lock_result = app_state.0.lock();
        if let Ok(mut guard) = lock_result {
            guard.backend_mut().run_disassembly_job(&job_for_thread);
        }
    });
    Ok(job_id)
}

/// Snapshot of one disassembly job.
#[tauri::command]
fn disassembly_job_status(
    state: State<'_, AppState>,
    job_id: String,
) -> Result<JobDto, ApiError> {
    lock(&state)?.backend_mut().disassembly_job_status(&job_id)
}

/// Request cancellation of a running disassembly job.
#[tauri::command]
fn cancel_disassembly_job(
    state: State<'_, AppState>,
    job_id: String,
) -> Result<bool, ApiError> {
    lock(&state)?.backend_mut().cancel_disassembly_job(&job_id)
}

/// Finished DTO for one disassembly job, when available.
#[tauri::command]
fn disassembly_job_result(
    state: State<'_, AppState>,
    job_id: String,
) -> Result<Option<DisassemblyDto>, ApiError> {
    lock(&state)?.backend_mut().disassembly_job_result(&job_id)
}

/// Load and integrity-verify a saved case bundle by case id.
#[tauri::command]
fn load_case_bundle(
    state: State<'_, AppState>,
    case_id: String,
) -> Result<CaseBundlePreviewDto, ApiError> {
    lock(&state)?.backend_mut().load_case_bundle(&case_id)
}

/// Create a new project in an analyst-chosen directory (migrated + persisted).
#[tauri::command]
fn create_project(
    state: State<'_, AppState>,
    request: CreateProjectRequest,
) -> Result<ProjectDto, ApiError> {
    lock(&state)?.backend_mut().create_project(request)
}

/// Open an existing project directory.
#[tauri::command]
fn open_project(
    state: State<'_, AppState>,
    request: OpenProjectRequest,
) -> Result<ProjectDto, ApiError> {
    lock(&state)?.backend_mut().open_project(request)
}

/// Current project DTO, or NOT_FOUND when none is open.
#[tauri::command]
fn current_project(state: State<'_, AppState>) -> Result<ProjectDto, ApiError> {
    lock(&state)?.backend_mut().current_project()
}

/// Close the current project (if any). Returns whether one was open.
#[tauri::command]
fn close_project(state: State<'_, AppState>) -> Result<bool, ApiError> {
    Ok(lock(&state)?.backend_mut().close_project())
}

/// Stored workspace layout JSON for the open project, if any.
#[tauri::command]
fn get_workspace_layout(
    state: State<'_, AppState>,
) -> Result<Option<String>, ApiError> {
    lock(&state)?.backend_mut().workspace_layout()
}

/// Persist workspace layout JSON (size-capped, object-only; see app-services).
#[tauri::command]
fn set_workspace_layout(
    state: State<'_, AppState>,
    request: SetWorkspaceLayoutRequest,
) -> Result<(), ApiError> {
    lock(&state)?.backend_mut().set_workspace_layout(request)
}

/// Native folder picker for create/open dialogs. Returns the chosen path,
/// or `None` when the analyst cancels. This is the only filesystem-adjacent
/// capability the shell exposes (PLAN App. J.4: dialog scoped to
/// user-chosen paths; no shell/fs-write capability is granted to the WebView).
#[tauri::command]
async fn pick_project_dir(app: tauri::AppHandle) -> Result<Option<String>, ApiError> {
    use tauri_plugin_dialog::DialogExt;
    let picked = app.dialog().file().blocking_pick_folder();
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
    lock(&state)?.backend_mut().import_binary(request)
}

/// Image summaries for the open project.
#[tauri::command]
fn list_images(state: State<'_, AppState>) -> Result<Vec<ImageSummaryDto>, ApiError> {
    lock(&state)?.backend_mut().list_images()
}

/// Bounded detail (sections + first symbol/string pages) for one image.
#[tauri::command]
fn image_detail(
    state: State<'_, AppState>,
    image_id: String,
) -> Result<ImageDetailDto, ApiError> {
    lock(&state)?.backend_mut().image_detail(&image_id)
}

/// Disassemble one image (recursive traversal primary; linear available).
#[tauri::command]
fn disassemble(
    state: State<'_, AppState>,
    request: DisassembleRequest,
) -> Result<DisassemblyDto, ApiError> {
    lock(&state)?.backend_mut().disassemble(request)
}

/// Dispatch one MCP JSON-RPC request through the same service instance as the
/// desktop shell. Notifications return `None`; protocol errors are encoded in
/// the JSON-RPC response rather than leaking a Tauri-specific error shape.
#[tauri::command]
fn mcp_dispatch(
    state: State<'_, AppState>,
    request: JsonRpcRequest,
) -> Result<Option<JsonRpcResponse>, ApiError> {
    Ok(lock(&state)?.handle(request))
}

/// Prepare a bounded, provider-neutral AI context from real image facts.
/// This command never calls a model and never returns an AI claim.
#[tauri::command]
fn ai_prepare_binary(
    state: State<'_, AppState>,
    image_id: String,
    question: Option<String>,
) -> Result<Investigation, ApiError> {
    ai_agents::investigate_binary(lock(&state)?.backend_mut(), &image_id, question.as_deref()).map_err(|error| {
        ApiError::from(RavelError::Backend {
            name: "ai-agents".into(),
            msg: error.to_string(),
        })
    })
}

/// Native file picker for binary import; `None` on cancel.
#[tauri::command]
async fn pick_binary_file(app: tauri::AppHandle) -> Result<Option<String>, ApiError> {
    use tauri_plugin_dialog::DialogExt;
    let picked = app.dialog().file().blocking_pick_file();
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
        .manage(AppState(Mutex::new({
            let mut server = McpServer::new(services);
            server.set_max_tier(PermissionTier::Analysis);
            server
        })))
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
            disassemble,
            mcp_dispatch,
            ai_prepare_binary,
            release_status,
            onboarding_status,
            case_bundle_preview,
            save_case_bundle,
            load_case_bundle,
            image_bytes_window,
            image_intelligence,
            image_diff,
            image_pseudocode,
            convert_pseudocode,
            convert_all_code,
            image_functions,
            image_xrefs,
            image_annotations,
            add_annotation,
            image_call_graph,
            start_disassembly_job,
            disassembly_job_status,
            cancel_disassembly_job,
            disassembly_job_result
        ])
        .run(tauri::generate_context!())
        .expect("error while running RAVEL desktop shell");
}

/// Default entrypoint used by `src/main.rs`.
pub fn run() {
    run_with_services(AppServices::new());
}

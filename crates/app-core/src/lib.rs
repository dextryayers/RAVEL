//! RAVEL `app-core` — use-case orchestration (PLAN §14).
//!
//! Owns configuration and the project lifecycle (create/open/info/audit) on top
//! of `project-store`, publishing domain events on `event-system`. It knows
//! nothing about Tauri, the frontend, Ghidra/Rizin, or LLM vendors — those are
//! adapters over this crate (`app-services`, PHASE-08 MCP, PHASE-09 AI).

use app_domain::{
    AnnotationRecord, BinaryImage, FunctionRecord, SectionRecord, StringRecord, SymbolRecord,
    XrefRecord,
};
use architecture_core::{
    provider_id_for_arch, ArchMode, ArchitectureRegistry, Endianness, FlowKind,
};
use disassembler::{
    function_candidates, linear_sweep, recursive_traversal, scan_pointer_tables,
    BasicBlock, CandidateSeed, FunctionCandidate, ImageView, SeedKind, TraversalLimits,
};
use event_system::{DomainEvent, EventBus};
use project_store::{AnalysisRunRecord, BasicBlockInsert, ProjectDbInfo, ProjectStore};
use serde::{Deserialize, Serialize};
use shared_types::{now_ms, AddrRef, Confidence, FactMeta, FunctionId, ImageId, Limits, Provenance, RavelError, RunId, Rva};
use std::path::Path;
use telemetry::AuditEvent;

pub use binary_loader::RawParams;

/// Page size for detail listings (service DTO caps live in app-services;
/// this is the store-page size the core walks).
const DETAIL_PAGE: u32 = 500;

/// Disassembly strategy selector (wire/service boundary).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum DisassemblyMode {
    /// Full-coverage linear sweep per executable section.
    Linear,
    /// Recursive traversal from entry/symbol/call seeds (primary).
    Recursive,
}

/// Outcome of one disassembly run (candidates persisted; instructions
/// returned for the caller to page/format — DTO caps live in services).
#[derive(Clone, Debug)]
pub struct DisassemblyOutcome {
    /// Run that produced these results (persisted in `analysis_run`).
    pub run_id: RunId,
    /// Decoded instructions (sorted).
    pub instructions: Vec<architecture_core::Instruction>,
    /// Total instructions decoded (== instructions.len() in PHASE-03 terms;
    /// kept explicit for DTO honesty fields).
    pub instruction_total: usize,
    /// Basic blocks.
    pub blocks: Vec<BasicBlock>,
    /// Total blocks.
    pub block_total: usize,
    /// Scored function candidates (also persisted as `function_t` rows).
    pub candidates: Vec<FunctionCandidate>,
    /// Indirect branch/call sites with unknown targets.
    pub unresolved_indirect: Vec<Rva>,
    /// True when traversal hit the instruction cap.
    pub truncated: bool,
}

/// Build the PHASE-03 architecture registry (all MVP providers).
fn architecture_registry() -> ArchitectureRegistry {
    let mut reg = ArchitectureRegistry::new();
    reg.register(Box::new(architecture_x86::X86Provider::x86_64()));
    reg.register(Box::new(architecture_x86::X86Provider::new(32)));
    reg.register(Box::new(architecture_x86::X86Provider::new(16)));
    reg.register(Box::new(architecture_arm::Arm64Provider));
    reg.register(Box::new(architecture_arm::ArmProvider));
    reg.register(Box::new(architecture_riscv::RiscvProvider::new(64)));
    reg.register(Box::new(architecture_riscv::RiscvProvider::new(32)));
    reg.register(Box::new(architecture_misc::MipsProvider::new(64)));
    reg.register(Box::new(architecture_misc::MipsProvider::new(32)));
    reg.register(Box::new(architecture_misc::PpcProvider::new(64)));
    reg.register(Box::new(architecture_misc::PpcProvider::new(32)));
    reg
}

/// Summary of one imported image (counts are exact store counts).
#[derive(Clone, Debug, PartialEq)]
pub struct ImportedImageSummary {
    /// Stored image record.
    pub image: BinaryImage,
    /// Sections persisted.
    pub sections: usize,
    /// Symbols persisted (incl. imports/exports).
    pub symbols: usize,
    /// Strings extracted + persisted.
    pub strings: usize,
    /// Relocations counted at parse time (not persisted as records).
    pub relocation_count: u64,
    /// Honest parser notes (slice choice, deferred formats…).
    pub notes: Vec<String>,
}

/// Bounded detail view of one image for inspectors (first page + totals).
#[derive(Clone, Debug, PartialEq)]
pub struct ImageDetail {
    /// Image record.
    pub image: BinaryImage,
    /// All sections (bounded by the sections cap at import).
    pub sections: Vec<SectionRecord>,
    /// First page of symbols.
    pub symbols: Vec<SymbolRecord>,
    /// Total symbols stored.
    pub symbols_total: u64,
    /// First page of strings.
    pub strings: Vec<StringRecord>,
    /// Total strings stored.
    pub strings_total: u64,
}

/// Runtime configuration (defaults are the PLAN App. J.2 caps).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Config {
    /// Resource limits enforced across loader/graph/IPC.
    pub limits: Limits,
    /// Scheduler concurrency (analysis passes, decompiles).
    pub max_concurrent_tasks: usize,
    /// Scheduler queue bound beyond concurrency (backpressure).
    pub task_queue_bound: usize,
}

impl Default for Config {
    fn default() -> Self {
        Self {
            limits: Limits::default(),
            max_concurrent_tasks: 4,
            task_queue_bound: 64,
        }
    }
}

impl Config {
    /// Validate limits and scheduler caps (zero is a configuration bug, not a default).
    pub fn validate(&self) -> Result<(), RavelError> {
        self.limits.validate()?;
        if self.max_concurrent_tasks == 0 || self.task_queue_bound == 0 {
            return Err(RavelError::Internal {
                bug: "scheduler caps must be > 0".into(),
            });
        }
        // Ceilings (PHASE-02): absurd caps defeat backpressure by design.
        if self.max_concurrent_tasks > 256 {
            return Err(RavelError::Internal {
                bug: format!(
                    "max_concurrent_tasks={} exceeds ceiling 256",
                    self.max_concurrent_tasks
                ),
            });
        }
        if self.task_queue_bound > 10_000 {
            return Err(RavelError::Internal {
                bug: format!(
                    "task_queue_bound={} exceeds ceiling 10000",
                    self.task_queue_bound
                ),
            });
        }
        Ok(())
    }
}

/// AI provider kinds behind the provider seam (PLAN §28/App. H.5). The
/// concrete clients land in PHASE-09 (`ai-providers`); PHASE-01 fixes the
/// configuration shape only — no network client exists yet.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum ProviderKind {
    /// No AI provider configured (local-only analysis; honest default).
    #[default]
    None,
    /// Local Ollama server.
    Ollama,
    /// OpenAI-compatible HTTP endpoint.
    OpenAiCompatible,
}

/// Provider configuration (TOML `[provider]`). `api_key_secret` is the
/// *name* of a secret in the OS-keystore/env seam (`telemetry`), never the
/// key itself — keys must not be written to config files or project DBs.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct ProviderConfig {
    /// Provider kind.
    #[serde(default)]
    pub kind: ProviderKind,
    /// Base URL (`http://localhost:11434` for local Ollama, `https://…`
    /// for remote OpenAI-compatible endpoints).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub base_url: Option<String>,
    /// Default model name, when the provider is probed the UI shows the
    /// probed capabilities verbatim (App. H.5) — this is only a preference.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub model: Option<String>,
    /// Name of the API-key secret in the secret store (never the key).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub api_key_secret: Option<String>,
}

impl ProviderConfig {
    /// Validate URL scheme and secret-name shape.
    pub fn validate(&self) -> Result<(), RavelError> {
        if let Some(url) = &self.base_url {
            let ok = url.starts_with("http://") || url.starts_with("https://");
            if !ok || url.len() <= "https://".len() {
                return Err(RavelError::Parse {
                    kind: "config provider".into(),
                    offset: None,
                    msg: format!("provider base_url must be http(s)://… , got {url:?}"),
                });
            }
        }
        if let Some(secret) = &self.api_key_secret {
            if !telemetry::is_valid_secret_name(secret) {
                return Err(RavelError::Parse {
                    kind: "config provider".into(),
                    offset: None,
                    msg: format!("api_key_secret {secret:?} is not a valid secret name"),
                });
            }
        }
        Ok(())
    }
}

/// Partial `[limits]` table from a config file; omitted fields keep the
/// `Limits::default()` values (PLAN App. J.2 caps).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Deserialize)]
pub struct LimitsToml {
    /// `[limits] max_file_bytes`.
    pub max_file_bytes: Option<u64>,
    /// `[limits] max_symbols`.
    pub max_symbols: Option<u64>,
    /// `[limits] max_sections`.
    pub max_sections: Option<u64>,
    /// `[limits] max_strings`.
    pub max_strings: Option<u64>,
    /// `[limits] max_graph_depth`.
    pub max_graph_depth: Option<u32>,
    /// `[limits] max_graph_nodes`.
    pub max_graph_nodes: Option<u64>,
    /// `[limits] max_ipc_payload_bytes`.
    pub max_ipc_payload_bytes: Option<u64>,
}

impl LimitsToml {
    fn merged(self) -> Limits {
        let d = Limits::default();
        Limits {
            max_file_bytes: self.max_file_bytes.unwrap_or(d.max_file_bytes),
            max_symbols: self.max_symbols.unwrap_or(d.max_symbols),
            max_sections: self.max_sections.unwrap_or(d.max_sections),
            max_strings: self.max_strings.unwrap_or(d.max_strings),
            max_graph_depth: self.max_graph_depth.unwrap_or(d.max_graph_depth),
            max_graph_nodes: self.max_graph_nodes.unwrap_or(d.max_graph_nodes),
            max_ipc_payload_bytes: self
                .max_ipc_payload_bytes
                .unwrap_or(d.max_ipc_payload_bytes),
        }
    }
}

/// On-disk configuration file (`ravel.toml`): limits, scheduler caps,
/// projects directory, and the AI provider seam. Loaded by the desktop
/// shell (`RAVEL_CONFIG` env or user config dir in PHASE-06) and validated
/// before use — an invalid file is a typed error, never silently ignored
/// by core code (the shell logs and falls back to defaults at startup).
#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize)]
pub struct AppSettings {
    /// Partial limits; omitted fields take `Limits::default()`.
    #[serde(default)]
    pub limits: LimitsToml,
    /// Max concurrent background tasks (default 4).
    #[serde(default)]
    pub max_concurrent_tasks: Option<usize>,
    /// Scheduler queue bound beyond concurrency (default 64).
    #[serde(default)]
    pub task_queue_bound: Option<usize>,
    /// Default directory for the project picker (display default only;
    /// projects always live where the analyst chose).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub projects_dir: Option<String>,
    /// AI provider seam configuration.
    #[serde(default)]
    pub provider: ProviderConfig,
}

impl AppSettings {
    /// Parse settings from TOML text (partial files allowed).
    pub fn from_toml_str(text: &str) -> Result<Self, RavelError> {
        let settings: Self = toml::from_str(text).map_err(|e| RavelError::Parse {
            kind: "config".into(),
            offset: None,
            msg: e.to_string(),
        })?;
        settings.validate()?;
        Ok(settings)
    }

    /// Load settings from a TOML file. A missing file is an `Io` error so
    /// callers can distinguish "not configured" from "configured badly".
    pub fn load_from_toml_file(path: &Path) -> Result<Self, RavelError> {
        let text = std::fs::read_to_string(path)?;
        Self::from_toml_str(&text)
    }

    /// Effective runtime `Config` (merged limits + scheduler caps).
    pub fn to_config(&self) -> Config {
        let d = Config::default();
        Config {
            limits: self.limits.merged(),
            max_concurrent_tasks: self.max_concurrent_tasks.unwrap_or(d.max_concurrent_tasks),
            task_queue_bound: self.task_queue_bound.unwrap_or(d.task_queue_bound),
        }
    }

    /// Validate merged limits, scheduler caps, and provider seam.
    pub fn validate(&self) -> Result<(), RavelError> {
        self.to_config().validate()?;
        self.provider.validate()
    }
}

/// Application core bound to one open project store + event bus.
pub struct AppCore {
    store: ProjectStore,
    bus: EventBus,
    config: Config,
}

impl AppCore {
    /// Create a new project in `dir`, migrate, and announce `ProjectOpened`.
    pub fn create_project(
        dir: &Path,
        name: &str,
        app_version: &str,
        config: Config,
        bus: EventBus,
    ) -> Result<Self, RavelError> {
        config.validate()?;
        let store = ProjectStore::create_in(dir, name, app_version)?;
        let core = Self {
            store,
            bus,
            config,
        };
        core.announce_opened()?;
        Ok(core)
    }

    /// Open an existing project directory.
    pub fn open_project(dir: &Path, config: Config, bus: EventBus) -> Result<Self, RavelError> {
        config.validate()?;
        let store = ProjectStore::open(dir)?;
        let core = Self {
            store,
            bus,
            config,
        };
        core.announce_opened()?;
        Ok(core)
    }

    /// In-memory core for tests/demos (no project row; `info()` will report
    /// `NotFound` until a project exists — by design, no fake data).
    pub fn open_in_memory(config: Config, bus: EventBus) -> Result<Self, RavelError> {
        config.validate()?;
        Ok(Self {
            store: ProjectStore::open_in_memory()?,
            bus,
            config,
        })
    }

    fn announce_opened(&self) -> Result<(), RavelError> {
        if let Ok(project) = self.store.project() {
            self.bus.publish(DomainEvent::ProjectOpened {
                project_id: project.id,
            });
        }
        Ok(())
    }

    /// Active configuration.
    pub fn config(&self) -> &Config {
        &self.config
    }
    /// Underlying store (repositories).
    pub fn store(&self) -> &ProjectStore {
        &self.store
    }
    /// Event bus handle.
    pub fn bus(&self) -> &EventBus {
        &self.bus
    }
    /// Project info snapshot (name, schema version, integrity).
    pub fn info(&self) -> Result<ProjectDbInfo, RavelError> {
        self.store.info()
    }
    /// Append an audit event to the project log.
    pub fn record_audit(&self, event: &AuditEvent) -> Result<(), RavelError> {
        self.store.append_audit(event)
    }

    /// Import a binary file into the open project (PHASE-02): bounded
    /// load + parse + persist sections/symbols/strings. The source file is
    /// referenced by SHA-256, never copied wholesale. Re-importing the
    /// same hash is a typed `Conflict`, never a silent duplicate.
    pub fn import_binary(
        &self,
        path: &Path,
        raw: Option<&RawParams>,
    ) -> Result<Vec<ImportedImageSummary>, RavelError> {
        let project = self.store.project()?;
        let loaded = binary_loader::load_file(path, project.id, &self.config.limits, raw)?;
        let existing = self.store.list_images()?;
        let mut summaries = Vec::with_capacity(loaded.len());
        for item in loaded {
            if existing.iter().any(|e| e.sha256 == item.image.sha256) {
                let meta = FactMeta::new(
                    Provenance::Parser {
                        format: "binary-loader".into(),
                        version: env!("CARGO_PKG_VERSION").into(),
                    },
                    Confidence::Confirmed,
                    "image already imported (same SHA-256)",
                );
                return Err(RavelError::Conflict {
                    fact: format!("image sha256={}", item.image.sha256),
                    existing: meta.clone(),
                    incoming: meta,
                });
            }
            self.store.insert_image(&item.image)?;
            self.store.insert_address_space(&item.parsed.space)?;
            self.store.insert_sections(&item.parsed.sections)?;
            self.store.insert_symbols(&item.parsed.symbols)?;
            self.store.insert_strings(&item.strings)?;
            let _ = self.record_audit(
                &AuditEvent::new("analyst", "binary.import", "ok")
                    .with_tier(2)
                    .with_detail(serde_json::json!({
                        "image_id": item.image.id.to_string(),
                        "sha256": item.image.sha256,
                        "format": item.parsed.format,
                        "arch": item.image.arch,
                        "sections": item.parsed.sections.len(),
                        "symbols": item.parsed.symbols.len(),
                        "strings": item.strings.len(),
                        "relocations": item.parsed.relocation_count,
                    })),
            );
            self.bus.publish(DomainEvent::ImageImported {
                image_id: item.image.id,
                format: item.parsed.format.clone(),
            });
            summaries.push(ImportedImageSummary {
                sections: item.parsed.sections.len(),
                symbols: item.parsed.symbols.len(),
                strings: item.strings.len(),
                relocation_count: item.parsed.relocation_count,
                notes: item.parsed.notes.clone(),
                image: item.image.clone(),
            });
        }
        Ok(summaries)
    }

    /// All images in the open project (insertion order).
    pub fn list_images(&self) -> Result<Vec<BinaryImage>, RavelError> {
        self.store.list_images()
    }

    /// Bounded detail for one image (sections complete, symbols/strings
    /// first page + exact totals for honest truncation flags).
    pub fn image_detail(&self, image_id: ImageId) -> Result<ImageDetail, RavelError> {
        let image = self
            .store
            .image(image_id)?
            .ok_or(RavelError::NotFound {
                what: "image",
                id: image_id.to_string(),
            })?;
        Ok(ImageDetail {
            sections: self.store.list_sections(image_id)?,
            symbols: self.store.list_symbols(image_id, DETAIL_PAGE, 0)?,
            symbols_total: self.store.count_for_image("symbol", image_id)?,
            strings: self.store.list_strings(image_id, DETAIL_PAGE, 0)?,
            strings_total: self.store.count_for_image("string_lit", image_id)?,
            image,
        })
    }

    /// Exact store counts for one image (sections/symbols/strings).
    pub fn image_counts(
        &self,
        image_id: ImageId,
    ) -> Result<(u64, u64, u64), RavelError> {
        Ok((
            self.store.count_for_image("segment", image_id)?,
            self.store.count_for_image("symbol", image_id)?,
            self.store.count_for_image("string_lit", image_id)?,
        ))
    }

    /// Read + hash-verify the source bytes for a stored image. A moved or
    /// mutated source file is a typed error — analysis must never silently
    /// switch to different bytes than the ones that were imported.
    pub fn image_bytes(&self, image_id: ImageId) -> Result<Vec<u8>, RavelError> {
        let image = self
            .store
            .image(image_id)?
            .ok_or(RavelError::NotFound {
                what: "image",
                id: image_id.to_string(),
            })?;
        let path = Path::new(&image.source_path);
        let len = std::fs::metadata(path)?.len();
        if len > self.config.limits.max_file_bytes {
            return Err(RavelError::Limit {
                resource: "file_bytes",
                limit: self.config.limits.max_file_bytes,
                observed: len,
            });
        }
        let bytes = std::fs::read(path)?;
        if binary_loader::sha256_hex(&bytes) != image.sha256 {
            return Err(RavelError::Parse {
                kind: "source changed".into(),
                offset: None,
                msg: format!(
                    "source file {} no longer matches imported sha256 {}",
                    image.source_path, image.sha256
                ),
            });
        }
        Ok(bytes)
    }

    /// Disassemble one imported image (PHASE-03 exit: `function.*` data
    /// end-to-end). Persists an `analysis_run` row, candidate functions,
    /// and their basic blocks; returns the full decoded stream for the
    /// service layer to page. Source bytes are hash-verified first.
    /// Stored function candidates for one image, RVA order.
    pub fn list_functions(
        &self,
        image_id: ImageId,
    ) -> Result<Vec<FunctionRecord>, RavelError> {
        self.store.list_functions(image_id, None)
    }

    /// Stored cross-references for one image, optionally filtered by target.
    pub fn list_xrefs(
        &self,
        image_id: ImageId,
        to_rva: Option<Rva>,
        limit: u32,
    ) -> Result<Vec<XrefRecord>, RavelError> {
        self.store.list_xrefs(image_id, to_rva, limit)
    }

    /// Stored analyst annotations for one image, optionally filtered by RVA.
    pub fn list_annotations(
        &self,
        image_id: ImageId,
        rva: Option<Rva>,
        limit: u32,
    ) -> Result<Vec<AnnotationRecord>, RavelError> {
        self.store.list_annotations(image_id, rva, limit)
    }

    /// Persist one analyst annotation and return it unchanged.
    pub fn add_annotation(
        &self,
        annotation: AnnotationRecord,
    ) -> Result<AnnotationRecord, RavelError> {
        self.store
            .insert_annotations(std::slice::from_ref(&annotation))?;
        Ok(annotation)
    }

    /// Disassemble one image (recursive primary, linear on request).
    pub fn disassemble(
        &self,
        image_id: ImageId,
        mode: DisassemblyMode,
        thumb: bool,
    ) -> Result<DisassemblyOutcome, RavelError> {
        self.disassemble_with_control(image_id, mode, thumb, &|| false, &|_, _| {})
    }

    /// Disassemble with cooperative cancellation and progress reporting.
    /// `cancelled` is polled during traversal; cancellation returns the
    /// partial outcome with `truncated = true` and records the run as
    /// cancelled instead of done.
    pub fn disassemble_with_control(
        &self,
        image_id: ImageId,
        mode: DisassemblyMode,
        thumb: bool,
        cancelled: &dyn Fn() -> bool,
        progress: &dyn Fn(u8, &str),
    ) -> Result<DisassemblyOutcome, RavelError> {
        let image = self
            .store
            .image(image_id)?
            .ok_or(RavelError::NotFound {
                what: "image",
                id: image_id.to_string(),
            })?;
        let arch = image.arch.clone().ok_or_else(|| RavelError::Unsupported {
            feature: "disassemble".into(),
            reason: "image has no recorded architecture (raw imports need an arch parameter)"
                .into(),
        })?;
        let provider_id = provider_id_for_arch(&arch).ok_or_else(|| RavelError::Unsupported {
            feature: format!("disassemble arch {arch}"),
            reason: "no decoder provider for this architecture in this build".into(),
        })?;
        let registry = architecture_registry();
        let provider = registry.get(provider_id).ok_or_else(|| RavelError::Unsupported {
            feature: format!("disassemble provider {provider_id}"),
            reason: "provider not registered".into(),
        })?;

        let sections = self.store.list_sections(image_id)?;
        let bytes = self.image_bytes(image_id)?;
        let view = ImageView::new(&bytes, &sections);
        let spaces = self.store.list_address_spaces(image_id)?;
        let space_id = spaces
            .first()
            .map(|s| s.id)
            .ok_or_else(|| RavelError::Internal {
                bug: format!("image {image_id} has no address space row"),
            })?;
        let template = shared_types::AddrRef::new(image_id, space_id, Rva(0));
        let arch_mode = if provider_id == "arm" && thumb {
            ArchMode::Thumb
        } else {
            ArchMode::Default
        };
        let limits = TraversalLimits::default();

        // Seeds: entry point + defined function symbols.
        let mut seeds: Vec<CandidateSeed> = Vec::new();
        if let Some(entry) = image.entry_rva {
            seeds.push(CandidateSeed {
                rva: entry,
                kind: SeedKind::EntryPoint,
            });
        }
        let sym_total = self.store.count_for_image("symbol", image_id)?;
        let mut offset = 0u32;
        while (offset as u64) < sym_total {
            let page = self.store.list_symbols(image_id, DETAIL_PAGE, offset)?;
            if page.is_empty() {
                break;
            }
            for sym in &page {
                if sym.kind == "function" {
                    if let Some(rva) = sym.rva {
                        seeds.push(CandidateSeed {
                            rva,
                            kind: SeedKind::Symbol {
                                name: sym.name.clone(),
                            },
                        });
                    }
                }
            }
            offset += page.len() as u32;
        }
        // Data references: string starts + pointer-table scan.
        let mut data_refs: std::collections::HashSet<Rva> = std::collections::HashSet::new();
        let str_total = self.store.count_for_image("string_lit", image_id)?;
        let mut offset = 0u32;
        while (offset as u64) < str_total {
            let page = self.store.list_strings(image_id, DETAIL_PAGE, offset)?;
            if page.is_empty() {
                break;
            }
            for s in &page {
                data_refs.insert(s.rva);
            }
            offset += page.len() as u32;
        }
        let ptr_size = (provider.address_width() / 8) as usize;
        let little_endian = provider.endianness() == Endianness::Little;
        for target in scan_pointer_tables(&view, little_endian, ptr_size) {
            data_refs.insert(target);
            seeds.push(CandidateSeed {
                rva: target,
                kind: SeedKind::PointerTable,
            });
        }

        let pass_name = match mode {
            DisassemblyMode::Linear => "disassemble-linear",
            DisassemblyMode::Recursive => "disassemble-recursive",
        };
        let mut run = AnalysisRunRecord {
            id: RunId::new(),
            image_id,
            pass: pass_name.into(),
            pass_version: 1,
            status: "running".into(),
            started_at_ms: now_ms(),
            finished_at_ms: None,
            stats_json: None,
        };
        self.store.insert_run(&run)?;
        self.bus.publish(DomainEvent::AnalysisProgress {
            image_id,
            run_id: run.id,
            percent: 0,
            message: format!("{pass_name} started"),
        });

        let alignment: u64 = if provider_id == "x86_64" { 16 } else { 4 };
        let outcome = self.run_disassembly(
            run.id,
            &view,
            provider,
            &template,
            &seeds,
            &data_refs,
            mode,
            arch_mode,
            &limits,
            alignment,
            cancelled,
            progress,
        );
        match &outcome {
            Ok(o) => {
                run.status = if cancelled() { "cancelled".into() } else { "done".into() };
                run.finished_at_ms = Some(now_ms());
                run.stats_json = Some(
                    serde_json::json!({
                        "instructions": o.instructions.len(),
                        "blocks": o.blocks.len(),
                        "candidates": o.candidates.len(),
                        "unresolved_indirect": o.unresolved_indirect.len(),
                        "truncated": o.truncated,
                    })
                    .to_string(),
                );
                let _ = self.store.finish_run(&run);
                let _ = self.record_audit(
                    &AuditEvent::new("analyst", pass_name, "ok")
                        .with_tier(1)
                        .with_detail(serde_json::json!({
                            "image_id": image_id.to_string(),
                            "run_id": run.id.to_string(),
                            "instructions": o.instructions.len(),
                            "candidates": o.candidates.len(),
                        })),
                );
                self.bus.publish(DomainEvent::AnalysisProgress {
                    image_id,
                    run_id: run.id,
                    percent: 100,
                    message: format!("{pass_name} completed"),
                });
                self.bus.publish(DomainEvent::GraphInvalidated {
                    image_id,
                    affected_nodes: o.candidates.len() as u64,
                });
            }
            Err(e) => {
                run.status = "failed".into();
                run.finished_at_ms = Some(now_ms());
                run.stats_json = Some(serde_json::json!({"error": e.to_string()}).to_string());
                let _ = self.store.finish_run(&run);
                let _ = self.record_audit(
                    &AuditEvent::new("analyst", pass_name, "error")
                        .with_tier(1)
                        .with_detail(serde_json::json!({
                            "image_id": image_id.to_string(),
                            "run_id": run.id.to_string(),
                            "error": e.to_string(),
                        })),
                );
                self.bus.publish(DomainEvent::AnalysisProgress {
                    image_id,
                    run_id: run.id,
                    percent: 100,
                    message: format!("{pass_name} failed: {e}"),
                });
            }
        }
        outcome.map(|o| DisassemblyOutcome {
            run_id: run.id,
            instruction_total: o.instructions.len(),
            block_total: o.blocks.len(),
            instructions: o.instructions,
            blocks: o.blocks,
            candidates: o.candidates,
            unresolved_indirect: o.unresolved_indirect,
            truncated: o.truncated,
        })
    }

    #[allow(clippy::too_many_arguments)]
    fn run_disassembly(
        &self,
        run_id: RunId,
        view: &ImageView<'_>,
        provider: &dyn architecture_core::ArchitectureProvider,
        template: &AddrRef,
        seeds: &[CandidateSeed],
        data_refs: &std::collections::HashSet<Rva>,
        mode: DisassemblyMode,
        arch_mode: ArchMode,
        limits: &TraversalLimits,
        alignment: u64,
        cancelled: &dyn Fn() -> bool,
        progress: &dyn Fn(u8, &str),
    ) -> Result<DisassemblyOutcome, RavelError> {
        let (instructions, blocks, unresolved, truncated) = match mode {
            DisassemblyMode::Linear => {
                let mut all = Vec::new();
                for sec in view.executable_ranges() {
                    let part = disassembler::linear_sweep_controlled(
                        view,
                        provider,
                        template,
                        Rva(sec.0),
                        Rva(sec.1),
                        arch_mode,
                        limits,
                        cancelled,
                    )?;
                    all.extend(part);
                }
                let seed_set: std::collections::HashSet<u64> =
                    seeds.iter().map(|s| s.rva.as_u64()).collect();
                let blocks = disassembler::build_blocks(&all, &seed_set);
                (all, blocks, Vec::new(), cancelled())
            }
            DisassemblyMode::Recursive => {
                let seed_rvas: Vec<Rva> = seeds.iter().map(|s| s.rva).collect();
                let result = disassembler::recursive_traversal_controlled(
                    view,
                    provider,
                    template,
                    &seed_rvas,
                    arch_mode,
                    limits,
                    cancelled,
                    &|visited| {
                        progress(
                            10,
                            &format!("traversing ({visited} instructions decoded)"),
                        )
                    },
                );
                (
                    result.instructions,
                    result.blocks,
                    result.unresolved_indirect,
                    result.truncated,
                )
            }
        };

        let candidates = function_candidates(
            &instructions,
            &blocks,
            seeds,
            data_refs,
            alignment,
        );

        // Persist candidates + their blocks under the caller's run id.
        let mut fn_records: Vec<FunctionRecord> = Vec::with_capacity(candidates.len());
        let mut block_inserts: Vec<BasicBlockInsert> = Vec::new();
        for cand in &candidates {
            let fid = FunctionId::new();
            let entry = cand.entry_rva;
            let end = cand.end_rva;
            fn_records.push(FunctionRecord {
                id: fid,
                image_id: template.image,
                entry_rva: entry,
                end_rva: end,
                name: cand.name.clone(),
                confidence: cand.confidence,
                rationale: cand.rationale.clone(),
                run_id: Some(run_id),
                supersedes: None,
            });
            if let Some(end_rva) = end {
                for block in &blocks {
                    let bs = block.start_rva.as_u64();
                    if bs >= entry.as_u64() && bs < end_rva.as_u64() {
                        block_inserts.push(BasicBlockInsert {
                            function_id: fid,
                            start_rva: block.start_rva,
                            end_rva: block.end_rva,
                        });
                    }
                }
            }
        }
        progress(80, "persisting candidates and xrefs");
        self.store.insert_functions(&fn_records)?;
        self.store.insert_blocks(&block_inserts)?;
        let mut xref_records: Vec<XrefRecord> = Vec::new();
        for instruction in &instructions {
            let Some(target) = instruction.branch_target else {
                continue;
            };
            let kind = match instruction.flow {
                FlowKind::Call { .. } => "call",
                FlowKind::Jump { .. } => "jump",
                _ => continue,
            };
            xref_records.push(XrefRecord {
                image_id: template.image,
                from_rva: instruction.address.rva,
                to_rva: Some(target),
                kind: kind.to_string(),
                meta: FactMeta::new(
                    Provenance::Pass {
                        name: "disassembly-xrefs".to_string(),
                        version: 1,
                    },
                    instruction.confidence,
                    format!(
                        "{} at {:#x}",
                        instruction.mnemonic,
                        instruction.address.rva.as_u64()
                    ),
                )
                .with_run(run_id),
            });
        }
        for site in &unresolved {
            xref_records.push(XrefRecord {
                image_id: template.image,
                from_rva: *site,
                to_rva: None,
                kind: "indirect-site".to_string(),
                meta: FactMeta::new(
                    Provenance::Pass {
                        name: "disassembly-xrefs".to_string(),
                        version: 1,
                    },
                    Confidence::Unknown,
                    format!("unresolved indirect branch at {:#x}", site.as_u64()),
                )
                .with_run(run_id),
            });
        }
        self.store.insert_xrefs(&xref_records)?;

        Ok(DisassemblyOutcome {
            run_id,
            instruction_total: instructions.len(),
            block_total: blocks.len(),
            instructions,
            blocks,
            candidates,
            unresolved_indirect: unresolved,
            truncated,
        })
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::expect_used)]
mod tests {
    use super::*;

    fn temp_dir(tag: &str) -> std::path::PathBuf {
        let mut p = std::env::temp_dir();
        p.push(format!("ravel-core-test-{tag}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&p);
        p
    }

    #[test]
    fn config_validation() {
        assert!(Config::default().validate().is_ok());
        let mut bad = Config::default();
        bad.max_concurrent_tasks = 0;
        assert!(bad.validate().is_err());
        let mut bad2 = Config::default();
        bad2.limits.max_symbols = 0;
        assert!(bad2.validate().is_err());
    }

    #[test]
    fn config_rejects_oversized_scheduler_caps() {
        let mut bad = Config::default();
        bad.max_concurrent_tasks = 100_000;
        assert!(bad.validate().is_err());
        let mut bad2 = Config::default();
        bad2.task_queue_bound = 10_000_000;
        assert!(bad2.validate().is_err());
        let mut bad3 = Config::default();
        bad3.limits.max_ipc_payload_bytes = u64::MAX;
        assert!(bad3.validate().is_err());
    }

    #[tokio::test]
    async fn import_fixture_persists_and_detects_duplicates() {
        let dir = temp_dir("import");
        let core = AppCore::create_project(
            &dir,
            "import-demo",
            "0.1.0",
            Config::default(),
            EventBus::new(16),
        )
        .expect("create");
        let fixture = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../fixtures/bin/hello-elf.o");
        let summaries = core.import_binary(&fixture, None).expect("import");
        assert_eq!(summaries.len(), 1);
        let s = &summaries[0];
        assert_eq!(s.image.format, "elf");
        assert!(s.sections >= 1, "sections persisted");
        assert!(
            core.store()
                .list_symbols(s.image.id, 500, 0)
                .expect("symbols")
                .iter()
                .any(|x| x.name == "main"),
            "main symbol persisted"
        );
        let detail = core.image_detail(s.image.id).expect("detail");
        assert_eq!(detail.symbols_total as usize, s.symbols);
        assert_eq!(detail.image.sha256, s.image.sha256);
        let bytes = core.image_bytes(s.image.id).expect("bytes");
        assert_eq!(bytes.len() as u64, s.image.size_bytes);

        // Same hash again: typed Conflict, not a duplicate row.
        let err = core.import_binary(&fixture, None).expect_err("duplicate");
        assert_eq!(err.wire_code().as_str(), "CONFLICT", "{err:?}");

        // Unknown image detail: typed NotFound.
        let err = core
            .image_detail(shared_types::ImageId::new())
            .expect_err("missing image");
        assert_eq!(err.wire_code().as_str(), "NOT_FOUND");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[tokio::test]
    async fn disassemble_recursive_persists_candidates() {
        let dir = temp_dir("disasm");
        let core = AppCore::create_project(
            &dir,
            "disasm-demo",
            "0.1.0",
            Config::default(),
            EventBus::new(16),
        )
        .expect("create");
        let fixture = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../fixtures/bin/hello-elf");
        let summaries = core.import_binary(&fixture, None).expect("import");
        let image_id = summaries[0].image.id;

        let outcome = core
            .disassemble(image_id, DisassemblyMode::Recursive, false)
            .expect("disassemble");
        assert!(outcome.instructions.len() > 10, "instructions decoded");
        assert!(!outcome.candidates.is_empty(), "candidates scored");
        assert!(
            outcome
                .candidates
                .iter()
                .any(|c| c.name.as_deref() == Some("main")
                    && c.confidence == Confidence::Confirmed),
            "main is a Confirmed symbol candidate: {:?}",
            outcome.candidates.iter().map(|c| (&c.name, c.confidence)).collect::<Vec<_>>()
        );
        // Persisted under the run id.
        let stored = core
            .store()
            .list_functions(image_id, Some(outcome.run_id))
            .expect("stored functions");
        assert_eq!(stored.len(), outcome.candidates.len());
        assert!(stored.iter().any(|f| f.name.as_deref() == Some("main")));

        // Linear mode also works end-to-end (counts differ by strategy:
        // a desynced sweep can decode fewer, longer bogus instructions).
        let linear = core
            .disassemble(image_id, DisassemblyMode::Linear, false)
            .expect("linear");
        assert!(linear.instructions.len() > 10);
        // Note: a desynced linear sweep may miss the exact `main` entry
        // instruction, so no candidate assertion here (honest limitation —
        // recursive traversal is the primary producer, PLAN §18).
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn settings_partial_toml_merges_with_defaults() {
        let s = AppSettings::from_toml_str(
            r#"
            max_concurrent_tasks = 2
            [limits]
            max_symbols = 12345
            [provider]
            kind = "ollama"
            base_url = "http://localhost:11434"
            model = "qwen3"
            "#,
        )
        .expect("settings");
        let cfg = s.to_config();
        assert_eq!(cfg.max_concurrent_tasks, 2);
        assert_eq!(cfg.task_queue_bound, Config::default().task_queue_bound);
        assert_eq!(cfg.limits.max_symbols, 12345);
        assert_eq!(
            cfg.limits.max_file_bytes,
            Config::default().limits.max_file_bytes
        );
        assert_eq!(s.provider.kind, ProviderKind::Ollama);
        assert_eq!(s.provider.model.as_deref(), Some("qwen3"));
    }

    #[test]
    fn settings_empty_is_defaults_and_bad_values_rejected() {
        let s = AppSettings::from_toml_str("").expect("empty");
        assert_eq!(s.to_config(), Config::default());

        // Zero scheduler cap is a config bug, rejected at load.
        assert!(AppSettings::from_toml_str("max_concurrent_tasks = 0").is_err());
        // Zero limit rejected.
        assert!(AppSettings::from_toml_str("[limits]\nmax_symbols = 0\n").is_err());
        // Non-http(s) provider URL rejected.
        assert!(AppSettings::from_toml_str(
            "[provider]\nkind = \"ollama\"\nbase_url = \"ftp://x\"\n"
        )
        .is_err());
        // Secret *values* cannot be smuggled as names with spaces/dots.
        assert!(AppSettings::from_toml_str(
            "[provider]\nkind = \"open-ai-compatible\"\napi_key_secret = \"openai-key\"\n"
        )
        .is_ok()); // name-shaped: stored as reference only, value lives in keystore
        assert!(AppSettings::from_toml_str(
            "[provider]\napi_key_secret = \"has space\"\n"
        )
        .is_err());
    }

    #[test]
    fn settings_load_from_missing_file_is_io_error() {
        let p = std::path::Path::new("/definitely/not/here-ravel.toml");
        let e = AppSettings::load_from_toml_file(p).expect_err("missing file");
        assert!(matches!(e, RavelError::Io(_)), "{e:?}");
    }

    #[tokio::test]
    async fn disassemble_publishes_progress_and_graph_events() {
        let dir = temp_dir("disasm-events");
        let bus = EventBus::new(64);
        let mut rx = bus.subscribe();
        let core = AppCore::create_project(&dir, "disasm-events", "0.1.0", Config::default(), bus)
            .expect("create");
        let fixture = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../fixtures/bin/hello-elf");
        let summaries = core.import_binary(&fixture, None).expect("import");
        let image_id = summaries[0].image.id;
        while rx.try_recv().is_ok() {}

        let outcome = core
            .disassemble(image_id, DisassemblyMode::Recursive, false)
            .expect("disassemble");

        let mut events = Vec::new();
        while let Ok(event) = rx.try_recv() {
            events.push(event);
        }
        assert!(
            events.iter().any(|event| matches!(
                event,
                DomainEvent::AnalysisProgress { run_id, percent: 0, .. } if *run_id == outcome.run_id
            )),
            "start progress event missing: {events:?}"
        );
        assert!(
            events.iter().any(|event| matches!(
                event,
                DomainEvent::AnalysisProgress { run_id, percent: 100, .. } if *run_id == outcome.run_id
            )),
            "completion progress event missing: {events:?}"
        );
        assert!(
            events
                .iter()
                .any(|event| matches!(event, DomainEvent::GraphInvalidated { .. })),
            "graph invalidation missing: {events:?}"
        );
        let audit = core.store().list_audit(10).expect("audit");
        assert!(
            audit
                .iter()
                .any(|row| row.action == "disassemble-recursive" && row.decision == "ok"),
            "success audit row missing: {audit:?}"
        );
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[tokio::test]
    async fn create_project_announces_and_persists() {
        let dir = temp_dir("create");
        let bus = EventBus::new(16);
        let mut rx = bus.subscribe();
        let core = AppCore::create_project(&dir, "core-demo", "0.1.0", Config::default(), bus)
            .expect("create");
        assert_eq!(core.info().expect("info").project.name, "core-demo");
        let ev = rx.recv().await.expect("ProjectOpened event");
        assert!(matches!(ev, DomainEvent::ProjectOpened { .. }), "{ev:?}");
        core.record_audit(&AuditEvent::new("analyst", "project.create", "ok"))
            .expect("audit");
        assert_eq!(core.store().list_audit(5).expect("list").len(), 1);
        drop(core);
        let reopened = AppCore::open_project(
            &dir,
            Config::default(),
            EventBus::new(4),
        )
        .expect("reopen");
        assert_eq!(reopened.info().expect("info").project.name, "core-demo");
        let _ = std::fs::remove_dir_all(&dir);
    }
}

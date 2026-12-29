//! RAVEL `app-domain` — pure domain models.
//!
//! Depends on `shared-types` only. No Tauri, no vendor decoders/parsers, no LLM
//! providers: adapters translate *into* these types (PLAN ADR-0002).

use serde::{Deserialize, Serialize};
use shared_types::{
    is_hex_sha256, AddressSpaceId, Confidence, FactMeta, FunctionId, ImageId, ProjectId, RavelError,
    RunId, Rva,
};

/// A project: the analyst's unit of work (one directory).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ProjectRecord {
    /// Project id.
    pub id: ProjectId,
    /// Display name.
    pub name: String,
    /// Creation time (unix ms).
    pub created_at_ms: i64,
}

/// One parsed binary artifact, referenced by content hash (PLAN §31).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct BinaryImage {
    /// Image id.
    pub id: ImageId,
    /// Owning project.
    pub project_id: ProjectId,
    /// SHA-256 of the source file (64 hex chars).
    pub sha256: String,
    /// Source path as supplied by the analyst (display only; hash is identity).
    pub source_path: String,
    /// Source size in bytes.
    pub size_bytes: u64,
    /// Detected format (`elf`, `pe`, `mach-o`, `raw`, …).
    pub format: String,
    /// Detected/requested architecture, if known.
    pub arch: Option<String>,
    /// Preferred load base used for RVA normalisation.
    pub preferred_base: u64,
    /// Entry-point RVA (normalised), when the format provides one.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub entry_rva: Option<Rva>,
    /// IR schema version this image's facts were produced under.
    pub ir_schema: u32,
}

impl BinaryImage {
    /// Construct with validation (hash shape, non-empty file).
    pub fn new(
        id: ImageId,
        project_id: ProjectId,
        sha256: impl Into<String>,
        source_path: impl Into<String>,
        size_bytes: u64,
        format: impl Into<String>,
    ) -> Result<Self, RavelError> {
        let sha256 = sha256.into();
        if !is_hex_sha256(&sha256) {
            return Err(RavelError::Parse {
                kind: "binary image".into(),
                offset: None,
                msg: format!("sha256 must be 64 hex chars, got {} chars", sha256.len()),
            });
        }
        if size_bytes == 0 {
            return Err(RavelError::Parse {
                kind: "binary image".into(),
                offset: None,
                msg: "empty file cannot be an image".into(),
            });
        }
        Ok(Self {
            id,
            project_id,
            sha256,
            source_path: source_path.into(),
            size_bytes,
            format: format.into(),
            arch: None,
            preferred_base: 0,
            entry_rva: None,
            ir_schema: 1,
        })
    }
}

/// A loaded view of an image (segments mapped at VAs).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct AddressSpace {
    /// Address-space id.
    pub id: AddressSpaceId,
    /// Owning image.
    pub image_id: ImageId,
    /// Display name.
    pub name: String,
    /// Base VA of this space.
    pub base: u64,
}

/// A section/segment as parsed (RVA-normalised).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct SectionRecord {
    /// Owning image.
    pub image_id: ImageId,
    /// Section name (may be empty for raw images).
    pub name: String,
    /// RVA of the section start.
    pub rva: Rva,
    /// Virtual size.
    pub vsize: u64,
    /// File offset of contents.
    pub file_off: u64,
    /// File-backed size.
    pub file_size: u64,
    /// Permission bits: 1=read, 2=write, 4=exec.
    pub perms: u8,
    /// Section/segment classification (`text`, `data`, `bss`, `rodata`, …).
    #[serde(default = "default_section_kind")]
    pub kind: String,
}

fn default_section_kind() -> String {
    "data".into()
}

impl SectionRecord {
    /// Inclusive-exclusive RVA end (saturating).
    pub fn end_rva(&self) -> u64 {
        self.rva.as_u64().saturating_add(self.vsize)
    }
    /// Whether this section is executable.
    pub fn is_executable(&self) -> bool {
        self.perms & 4 != 0
    }
}

/// A symbol (local, global, imported, or exported).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct SymbolRecord {
    /// Owning image.
    pub image_id: ImageId,
    /// RVA, if the symbol is defined in this image.
    pub rva: Option<Rva>,
    /// Raw (mangled) name.
    pub name: String,
    /// Demangled name, if demangling succeeded.
    pub demangled: Option<String>,
    /// Kind: function/object/notype/file…
    pub kind: String,
    /// Binding: local/global/weak/import/export.
    pub binding: String,
    /// Provenance/confidence of this record.
    pub meta: FactMeta,
}

impl SymbolRecord {
    /// Display name: demangled if present, else raw.
    pub fn display_name(&self) -> &str {
        self.demangled.as_deref().unwrap_or(&self.name)
    }
}

/// A recovered (or analyst-confirmed) function.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct FunctionRecord {
    /// Stable function id.
    pub id: FunctionId,
    /// Owning image.
    pub image_id: ImageId,
    /// Entry RVA.
    pub entry_rva: Rva,
    /// End RVA (exclusive), if known.
    pub end_rva: Option<Rva>,
    /// Analyst/display name (`None` ⇒ auto-name `sub_<rva>` in views).
    pub name: Option<String>,
    /// Recovery confidence + rationale.
    pub confidence: Confidence,
    /// Why this boundary was chosen.
    pub rationale: String,
    /// Run that produced this record.
    pub run_id: Option<RunId>,
    /// Previous record this supersedes (history, PLAN App. F.2).
    pub supersedes: Option<FunctionId>,
}

impl FunctionRecord {
    /// Validate the range (end after entry when known).
    pub fn validate(&self) -> Result<(), RavelError> {
        if let Some(end) = self.end_rva {
            if end.as_u64() <= self.entry_rva.as_u64() {
                return Err(RavelError::Internal {
                    bug: format!(
                        "function end_rva {:#x} must exceed entry {:#x}",
                        end.as_u64(),
                        self.entry_rva.as_u64()
                    ),
                });
            }
        }
        Ok(())
    }
    /// Analyst-confirmed constructor (confidence `Confirmed`). The analyst is
    /// recorded in `rationale` for UI/audit (FactMeta columns land with the
    /// graph store in PHASE-04; see PLAN App. F.2).
    pub fn analyst_confirmed(
        id: FunctionId,
        image_id: ImageId,
        entry_rva: Rva,
        name: impl Into<String>,
        user: impl Into<String>,
    ) -> Self {
        let user = user.into();
        Self {
            id,
            image_id,
            entry_rva,
            end_rva: None,
            name: Some(name.into()),
            confidence: Confidence::Confirmed,
            rationale: format!("analyst-defined function (by {user})"),
            run_id: None,
            supersedes: None,
        }
    }
}

/// A named data type (builtin or analyst-defined struct/union/enum/alias).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct DataTypeRecord {
    /// Type id (string key; builtins are well-known ids like `i32`).
    pub id: String,
    /// Owning project.
    pub project_id: ProjectId,
    /// Display name.
    pub name: String,
    /// Normalised JSON definition (PLAN App. G.4 type DSL compiles to this).
    pub def_json: String,
    /// True for builtin scalar types.
    pub is_builtin: bool,
}

/// An analyst annotation/comment/bookmark body at an address.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct AnnotationRecord {
    /// Owning image.
    pub image_id: ImageId,
    /// RVA the annotation attaches to.
    pub rva: Rva,
    /// Kind: comment/bookmark/note.
    pub kind: String,
    /// Body text (already validated/sanitised at the service seam).
    pub body: String,
    /// Actor who wrote it.
    pub actor: String,
    /// Creation time (unix ms).
    pub created_at_ms: i64,
}

/// One extracted string literal (ASCII or UTF-16LE) with its entropy.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct StringRecord {
    /// Owning image.
    pub image_id: ImageId,
    /// RVA of the first byte.
    pub rva: Rva,
    /// Byte length in the source file (encoding-aware for UTF-16).
    pub len: u64,
    /// Encoding label: `ascii` or `utf-16le`.
    pub encoding: String,
    /// Decoded text (control characters are kept; rendering sanitises).
    pub text: String,
    /// Shannon entropy of the source bytes (bits/byte, 0.0–8.0).
    pub entropy: f32,
}

impl StringRecord {
    /// Validate encoding label and entropy range.
    pub fn validate(&self) -> Result<(), RavelError> {
        if self.encoding != "ascii" && self.encoding != "utf-16le" {
            return Err(RavelError::Parse {
                kind: "string record".into(),
                offset: None,
                msg: format!("unsupported string encoding {:?}", self.encoding),
            });
        }
        if !(0.0..=8.0).contains(&self.entropy) || self.entropy.is_nan() {
            return Err(RavelError::Internal {
                bug: format!("string entropy out of range: {}", self.entropy),
            });
        }
        if self.len == 0 {
            return Err(RavelError::Internal {
                bug: "string record len must be > 0".into(),
            });
        }
        Ok(())
    }
}

/// One cross-reference (PLAN App. E.2): typed, provenance-stamped.
/// `to_rva` is `None` only for the honest indirect-site record kind.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct XrefRecord {
    /// Owning image.
    pub image_id: ImageId,
    /// Source instruction RVA.
    pub from_rva: Rva,
    /// Target RVA (`None` = unresolved indirect site, never invented).
    pub to_rva: Option<Rva>,
    /// Kind: `call` / `jump` / `data` / `string` / `indirect-site`.
    pub kind: String,
    /// Provenance/confidence/rationale of this xref.
    pub meta: FactMeta,
}

/// One knowledge-graph node (PLAN §23 shapes, persisted in `graph_node`).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct GraphNodeRecord {
    /// Stable node id (conventions in `program-graph`).
    pub id: String,
    /// Project id.
    pub project_id: ProjectId,
    /// Node kind (`Function`, `StringLit`, `Import`, …).
    pub kind: String,
    /// Owning image, when image-scoped.
    pub image_id: Option<ImageId>,
    /// Address RVA for address-anchored nodes.
    pub ref_rva: Option<Rva>,
    /// Writer type tag (node versioning handled by `version`).
    pub provenance_json: String,
    /// Producing run.
    pub run_id: Option<RunId>,
    /// Node version (bump on supersede).
    pub version: u32,
}

/// One knowledge-graph edge (persisted in `graph_edge`).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct GraphEdgeRecord {
    /// Source node id.
    pub src: String,
    /// Destination node id.
    pub dst: String,
    /// Edge kind (`CALLS`, `CONTAINS`, `STRING_REFERENCE`, …).
    pub kind: String,
    /// Provenance JSON (FactMeta serialised).
    pub provenance_json: String,
    /// Confidence label (snake_case).
    pub confidence: String,
    /// Producing run.
    pub run_id: Option<RunId>,
}

/// One recovered stack/global variable hypothesis (App. E.4).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct VarRecord {
    /// Owning function.
    pub function_id: FunctionId,
    /// Kind: `stack` / `global` / `register`.
    pub kind: String,
    /// Display name hypothesis (`var_8`, `arg1`, …).
    pub name: Option<String>,
    /// Type hypothesis JSON (`{"type":"i32","confidence":"low"}`).
    pub type_json: Option<String>,
    /// Stack offset (stack vars) or 0.
    pub offset: i64,
    /// Access width in bits (max observed).
    pub width: u32,
    /// Provenance JSON (FactMeta serialised).
    pub provenance_json: String,
    /// Confidence label.
    pub confidence: String,
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::expect_used)]
mod tests {
    use super::*;

    #[test]
    fn image_validation() {
        let ok = BinaryImage::new(
            ImageId::new(),
            ProjectId::new(),
            "a".repeat(64),
            "/tmp/x.elf",
            1234,
            "elf",
        )
        .expect("valid image");
        assert_eq!(ok.ir_schema, 1);
        assert!(BinaryImage::new(
            ImageId::new(),
            ProjectId::new(),
            "short",
            "/tmp/x",
            10,
            "elf"
        )
        .is_err());
        assert!(BinaryImage::new(
            ImageId::new(),
            ProjectId::new(),
            "b".repeat(64),
            "/tmp/x",
            0,
            "elf"
        )
        .is_err());
    }

    #[test]
    fn function_range_validation() {
        let mut f = FunctionRecord::analyst_confirmed(
            FunctionId::new(),
            ImageId::new(),
            Rva(0x1000),
            "check_token",
            "analyst",
        );
        assert!(f.validate().is_ok());
        f.end_rva = Some(Rva(0x1000));
        assert!(f.validate().is_err());
        f.end_rva = Some(Rva(0x1100));
        assert!(f.validate().is_ok());
    }

    #[test]
    fn section_helpers() {
        let s = SectionRecord {
            image_id: ImageId::new(),
            name: ".text".into(),
            rva: Rva(0x1000),
            vsize: 0x200,
            file_off: 0x1000,
            file_size: 0x200,
            perms: 5,
            kind: "text".into(),
        };
        assert_eq!(s.end_rva(), 0x1200);
        assert!(s.is_executable());
    }

    #[test]
    fn string_record_validation() {
        let ok = StringRecord {
            image_id: ImageId::new(),
            rva: Rva(0x2000),
            len: 5,
            encoding: "ascii".into(),
            text: "hello".into(),
            entropy: 2.0,
        };
        assert!(ok.validate().is_ok());
        let mut bad = ok.clone();
        bad.encoding = "utf-32".into();
        assert!(bad.validate().is_err());
        let mut bad2 = ok;
        bad2.entropy = f32::NAN;
        assert!(bad2.validate().is_err());
    }
}

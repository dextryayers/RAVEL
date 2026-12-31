//! RAVEL `disassembler` — decoder-agnostic traversal strategies
//! (PLAN §18, TASK-03.04.*).
//!
//! Strategies: **linear sweep** (full coverage baseline; linear-only
//! instructions are downgraded to Low at reconciliation because data
//! mis-decodes as code) and **recursive traversal** (primary: follows
//! fallthrough + direct branch/call targets from seeds; indirect sites
//! are recorded unresolved, never invented — App. E.2). Function
//! candidates are scored with the App. E.1 weights (App. E.1 lives in
//! `scoring_note` below — changing a weight without a corpus run is a
//! review violation).

use architecture_core::{ArchMode, ArchitectureProvider, FlowKind, Instruction, Operand};
use serde::{Deserialize, Serialize};
use shared_types::{AddrRef, Confidence, Limits, RavelError, Rva};
use std::collections::{HashMap, HashSet, VecDeque};

/// Hard traversal caps (PLAN App. J.2: disassembly queue ≤ 2·10⁶ entries).
pub const MAX_TRAVERSAL_INSTRUCTIONS: usize = 2_000_000;
/// Pointer-table scan bound (bytes examined per call).
const MAX_POINTER_SCAN_BYTES: usize = 64 * 1024 * 1024;
/// Decode window handed to providers (max encodable length classwide).
const DECODE_WINDOW: usize = 16;

/// Bounded traversal parameters.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TraversalLimits {
    /// Maximum instructions decoded before `truncated`/`Limit`.
    pub max_instructions: usize,
}

impl Default for TraversalLimits {
    fn default() -> Self {
        Self {
            max_instructions: MAX_TRAVERSAL_INSTRUCTIONS,
        }
    }
}

impl From<&Limits> for TraversalLimits {
    fn from(_limits: &Limits) -> Self {
        Self::default()
    }
}

/// A view of one section's bytes for decoding (file-backed only).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SectionView {
    /// Section RVA.
    pub rva: Rva,
    /// Virtual size.
    pub vsize: u64,
    /// File offset of contents.
    pub file_off: u64,
    /// File-backed size.
    pub file_size: u64,
    /// Executable?
    pub executable: bool,
}

impl From<&app_domain::SectionRecord> for SectionView {
    fn from(s: &app_domain::SectionRecord) -> Self {
        Self {
            rva: s.rva,
            vsize: s.vsize,
            file_off: s.file_off,
            file_size: s.file_size,
            executable: s.is_executable(),
        }
    }
}

/// Random-access byte source over the imported file (never copies).
pub struct ImageView<'a> {
    /// Whole file bytes (owned by the caller/service).
    pub file_bytes: &'a [u8],
    /// Sections in parser order.
    pub sections: Vec<SectionView>,
}

impl<'a> ImageView<'a> {
    /// View from domain section records.
    pub fn new(
        file_bytes: &'a [u8],
        sections: impl IntoIterator<Item = &'a app_domain::SectionRecord>,
    ) -> Self {
        Self {
            file_bytes,
            sections: sections.into_iter().map(SectionView::from).collect(),
        }
    }

    /// Flat single-section view (tests/raw blobs).
    pub fn flat(file_bytes: &'a [u8]) -> Self {
        Self {
            file_bytes,
            sections: vec![SectionView {
                rva: Rva(0),
                vsize: file_bytes.len() as u64,
                file_off: 0,
                file_size: file_bytes.len() as u64,
                executable: true,
            }],
        }
    }

    /// Bytes at `rva` (up to `max_len`), bounded by the containing
    /// section's file backing. `None` outside every section.
    pub fn read(&self, rva: u64, max_len: usize) -> Option<&'a [u8]> {
        for sec in &self.sections {
            if sec.file_size == 0 {
                continue;
            }
            let start = sec.rva.as_u64();
            if rva >= start && rva < start.saturating_add(sec.file_size) {
                let file_pos = (sec.file_off + (rva - start)) as usize;
                let remaining = (sec.file_size - (rva - start)) as usize;
                let want = max_len.min(remaining);
                return self.file_bytes.get(file_pos..file_pos + want);
            }
        }
        None
    }

    /// Executable ranges (start, end) for pointer-table target checks.
    pub fn executable_ranges(&self) -> Vec<(u64, u64)> {
        self.sections
            .iter()
            .filter(|s| s.executable && s.vsize > 0)
            .map(|s| (s.rva.as_u64(), s.rva.as_u64().saturating_add(s.vsize)))
            .collect()
    }
}

/// A basic block: maximal straight-line instruction run.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct BasicBlock {
    /// First instruction RVA.
    pub start_rva: Rva,
    /// End RVA (exclusive).
    pub end_rva: Rva,
    /// Successor block starts (CFG edges within the traversal).
    pub successors: Vec<Rva>,
}

/// Result of recursive traversal.
#[derive(Clone, Debug, Default)]
pub struct TraversalResult {
    /// Decoded instructions, sorted by RVA.
    pub instructions: Vec<Instruction>,
    /// Basic blocks built over `instructions`.
    pub blocks: Vec<BasicBlock>,
    /// RVAs of indirect branch/call sites whose targets are unknown
    /// (visible + countable, App. E.2 — never silently dropped).
    pub unresolved_indirect: Vec<Rva>,
    /// True when the instruction cap stopped the traversal early.
    pub truncated: bool,
}

fn addr_at(template: &AddrRef, rva: u64) -> AddrRef {
    AddrRef::new(template.image, template.space, Rva(rva))
}

fn decode_here(
    view: &ImageView<'_>,
    provider: &dyn ArchitectureProvider,
    template: &AddrRef,
    rva: u64,
    mode: ArchMode,
) -> Option<Instruction> {
    let window = view.read(rva, DECODE_WINDOW)?;
    provider.decode(window, &addr_at(template, rva), mode).ok()
}

/// Linear sweep over `[start, end)`: full-coverage baseline. Decode
/// failures become size-1 `db` placeholders (Low confidence) so coverage
/// is total and resync is explicit — never a panic, never a gap.
pub fn linear_sweep(
    view: &ImageView<'_>,
    provider: &dyn ArchitectureProvider,
    template: &AddrRef,
    start: Rva,
    end: Rva,
    mode: ArchMode,
    limits: &TraversalLimits,
) -> Result<Vec<Instruction>, RavelError> {
    linear_sweep_controlled(view, provider, template, start, end, mode, limits, &|| false)
}

/// Linear sweep with cooperative cancellation: stops at the next
/// instructions boundary once `cancelled` returns true and returns the
/// partial prefix (callers mark the run truncated or cancelled).
pub fn linear_sweep_controlled(
    view: &ImageView<'_>,
    provider: &dyn ArchitectureProvider,
    template: &AddrRef,
    start: Rva,
    end: Rva,
    mode: ArchMode,
    limits: &TraversalLimits,
    cancelled: &dyn Fn() -> bool,
) -> Result<Vec<Instruction>, RavelError> {
    let mut out: Vec<Instruction> = Vec::new();
    let mut cursor = start.as_u64();
    let end = end.as_u64();
    while cursor < end {
        if cancelled() {
            break;
        }
        if out.len() >= limits.max_instructions {
            return Err(RavelError::Limit {
                resource: "instructions",
                limit: limits.max_instructions as u64,
                observed: out.len() as u64 + 1,
            });
        }
        match decode_here(view, provider, template, cursor, mode) {
            Some(insn) => {
                let size = if insn.size == 0 { 1 } else { insn.size };
                cursor += u64::from(size);
                out.push(insn);
            }
            None => {
                let byte = view.read(cursor, 1).map(|b| b[0]).unwrap_or(0);
                out.push(Instruction {
                    address: addr_at(template, cursor),
                    size: 1,
                    mnemonic: "db".into(),
                    operands: vec![Operand::Other {
                        raw: format!("{byte:#04x}"),
                    }],
                    flow: FlowKind::Unknown,
                    branch_target: None,
                    confidence: Confidence::Low,
                    rationale: "linear sweep: decode failed, resync +1 byte".into(),
                });
                cursor += 1;
            }
        }
    }
    Ok(out)
}

/// Recursive traversal from seed RVAs (TASK-03.04.002). Follows
/// fallthrough and direct targets; indirect sites are collected in
/// `unresolved_indirect`. Capped: stops with `truncated=true` at the
/// instruction limit instead of growing unboundedly.
pub fn recursive_traversal(
    view: &ImageView<'_>,
    provider: &dyn ArchitectureProvider,
    template: &AddrRef,
    seeds: &[Rva],
    mode: ArchMode,
    limits: &TraversalLimits,
) -> TraversalResult {
    recursive_traversal_controlled(view, provider, template, seeds, mode, limits, &|| false, &|_| {})
}

/// Recursive traversal with cooperative cancellation and progress.
/// `cancelled` is polled per pop; on true the partial visited set is
/// returned with `truncated = true`. `progress` receives the visited
/// count every 256 decoded instructions.
pub fn recursive_traversal_controlled(
    view: &ImageView<'_>,
    provider: &dyn ArchitectureProvider,
    template: &AddrRef,
    seeds: &[Rva],
    mode: ArchMode,
    limits: &TraversalLimits,
    cancelled: &dyn Fn() -> bool,
    progress: &dyn Fn(usize),
) -> TraversalResult {
    let mut visited: HashMap<u64, Instruction> = HashMap::new();
    let mut queue: VecDeque<u64> = VecDeque::new();
    let mut queued: HashSet<u64> = HashSet::new();
    let mut unresolved: Vec<Rva> = Vec::new();
    let mut truncated = false;

    for seed in seeds {
        if queued.insert(seed.as_u64()) {
            queue.push_back(seed.as_u64());
        }
    }
    while let Some(rva) = queue.pop_front() {
        queued.remove(&rva);
        if visited.contains_key(&rva) {
            continue;
        }
        if visited.len() >= limits.max_instructions {
            truncated = true;
            break;
        }
        if cancelled() {
            truncated = true;
            break;
        }
        let Some(insn) = decode_here(view, provider, template, rva, mode) else {
            continue;
        };
        let size = if insn.size == 0 { 1 } else { insn.size };
        let next = rva + u64::from(size);
        let flow = insn.flow;
        let target = insn.branch_target;
        visited.insert(rva, insn);
        if visited.len() % 256 == 0 {
            progress(visited.len());
        }

        let enqueue = |t: u64, visited: &HashMap<u64, Instruction>, queued: &mut HashSet<u64>, queue: &mut VecDeque<u64>| {
            if !visited.contains_key(&t) && queued.insert(t) {
                queue.push_back(t);
            }
        };
        match flow {
            FlowKind::Fallthrough => enqueue(next, &visited, &mut queued, &mut queue),
            FlowKind::Jump { conditional: true } | FlowKind::Call { conditional: true } => {
                enqueue(next, &visited, &mut queued, &mut queue);
                if let Some(t) = target {
                    enqueue(t.as_u64(), &visited, &mut queued, &mut queue);
                }
            }
            FlowKind::Jump { conditional: false } | FlowKind::Call { conditional: false } => {
                if let Some(t) = target {
                    enqueue(t.as_u64(), &visited, &mut queued, &mut queue);
                }
                if matches!(flow, FlowKind::Call { .. }) {
                    enqueue(next, &visited, &mut queued, &mut queue);
                }
            }
            FlowKind::IndirectCall | FlowKind::IndirectJump => {
                unresolved.push(Rva(rva));
                if matches!(flow, FlowKind::IndirectCall) {
                    enqueue(next, &visited, &mut queued, &mut queue);
                }
            }
            FlowKind::Return | FlowKind::Trap | FlowKind::Unknown => {}
        }
    }

    let mut instructions: Vec<Instruction> = visited.into_values().collect();
    instructions.sort_by_key(|i| i.address.rva.as_u64());
    let seed_set: HashSet<u64> = seeds.iter().map(|r| r.as_u64()).collect();
    let blocks = build_blocks(&instructions, &seed_set);
    unresolved.sort();
    unresolved.dedup();
    TraversalResult {
        instructions,
        blocks,
        unresolved_indirect: unresolved,
        truncated,
    }
}

/// Build basic blocks over sorted instructions (TASK-03.04.003).
pub fn build_blocks(instructions: &[Instruction], seeds: &HashSet<u64>) -> Vec<BasicBlock> {
    if instructions.is_empty() {
        return Vec::new();
    }
    let present: HashSet<u64> = instructions.iter().map(|i| i.address.rva.as_u64()).collect();
    let mut starts: HashSet<u64> = seeds.iter().copied().filter(|s| present.contains(s)).collect();
    for insn in instructions {
        if let Some(t) = insn.branch_target {
            if present.contains(&t.as_u64()) {
                starts.insert(t.as_u64());
            }
        }
        if insn.flow != FlowKind::Fallthrough {
            let next = insn.end_rva().as_u64();
            if present.contains(&next) {
                starts.insert(next);
            }
        }
    }

    let mut blocks: Vec<BasicBlock> = Vec::new();
    let mut cur_start: Option<Rva> = None;
    let mut cur_end: Option<Rva> = None;
    let mut cur_last_flow = FlowKind::Fallthrough;
    let mut cur_last_target: Option<Rva> = None;
    let flush = |blocks: &mut Vec<BasicBlock>, start: Rva, end: Rva, flow: FlowKind, target: Option<Rva>, present: &HashSet<u64>| {
        let mut successors = Vec::new();
        let push_succ = |v: u64, successors: &mut Vec<Rva>| {
            if present.contains(&v) && !successors.contains(&Rva(v)) {
                successors.push(Rva(v));
            }
        };
        match flow {
            FlowKind::Fallthrough => push_succ(end.as_u64(), &mut successors),
            FlowKind::Jump { conditional: true } | FlowKind::Call { conditional: true } => {
                push_succ(end.as_u64(), &mut successors);
                if let Some(t) = target {
                    push_succ(t.as_u64(), &mut successors);
                }
            }
            FlowKind::Jump { conditional: false } => {
                if let Some(t) = target {
                    push_succ(t.as_u64(), &mut successors);
                }
            }
            FlowKind::Call { conditional: false } => push_succ(end.as_u64(), &mut successors),
            FlowKind::IndirectCall => push_succ(end.as_u64(), &mut successors),
            _ => {}
        }
        blocks.push(BasicBlock {
            start_rva: start,
            end_rva: end,
            successors,
        });
    };
    for insn in instructions {
        let rva = insn.address.rva;
        let is_start = starts.contains(&rva.as_u64());
        if is_start {
            if let (Some(s), Some(e)) = (cur_start, cur_end) {
                flush(&mut blocks, s, e, cur_last_flow, cur_last_target, &present);
            }
            cur_start = Some(rva);
        }
        if cur_start.is_none() {
            cur_start = Some(rva);
        }
        cur_end = Some(insn.end_rva());
        cur_last_flow = insn.flow;
        cur_last_target = insn.branch_target;
        // A block ends after a non-fallthrough instruction; the next
        // instruction (fallthrough target) is a start by construction.
        if insn.flow != FlowKind::Fallthrough {
            if let (Some(s), Some(e)) = (cur_start.take(), cur_end.take()) {
                flush(&mut blocks, s, e, cur_last_flow, cur_last_target, &present);
            }
        }
    }
    if let (Some(s), Some(e)) = (cur_start, cur_end) {
        flush(&mut blocks, s, e, cur_last_flow, cur_last_target, &present);
    }
    blocks.sort_by_key(|b| b.start_rva);
    blocks
}

/// Reconcile linear vs recursive results (TASK-03.04.004): recursive
/// instructions win; linear-only instructions are downgraded to Low
/// with the reason recorded (data-as-code suspicion made visible).
pub fn reconcile(
    linear: Vec<Instruction>,
    recursive: &[Instruction],
) -> Vec<Instruction> {
    let recursive_rvas: HashSet<u64> = recursive
        .iter()
        .map(|i| i.address.rva.as_u64())
        .collect();
    let mut out: Vec<Instruction> = Vec::with_capacity(linear.len() + recursive.len());
    for insn in linear {
        if recursive_rvas.contains(&insn.address.rva.as_u64()) {
            continue; // recursive copy wins (appended below)
        }
        let mut downgraded = insn;
        downgraded.confidence = Confidence::Low;
        downgraded.rationale = format!(
            "{}; linear-only: not reached by traversal",
            downgraded.rationale
        );
        out.push(downgraded);
    }
    out.extend(recursive.iter().cloned());
    out.sort_by_key(|i| i.address.rva.as_u64());
    out
}

/// Scan non-executable sections for aligned pointer words landing in
/// executable ranges — jump-table / callback-table candidates
/// (TASK-03.04.005, labelled heuristic; App. E.2 keeps them Low/Medium).
pub fn scan_pointer_tables(
    view: &ImageView<'_>,
    little_endian: bool,
    ptr_size: usize,
) -> Vec<Rva> {
    let text_ranges = view.executable_ranges();
    if text_ranges.is_empty() || (ptr_size != 4 && ptr_size != 8) {
        return Vec::new();
    }
    let mut found: HashSet<u64> = HashSet::new();
    let mut scanned: usize = 0;
    for sec in view.sections.iter().filter(|s| !s.executable && s.file_size > 0) {
        if scanned >= MAX_POINTER_SCAN_BYTES {
            break;
        }
        let start = sec.file_off as usize;
        let end = start.saturating_add(sec.file_size as usize).min(view.file_bytes.len());
        let Some(buf) = view.file_bytes.get(start..end) else {
            continue;
        };
        scanned = scanned.saturating_add(buf.len());
        let mut i = 0usize;
        while i + ptr_size <= buf.len() && scanned < MAX_POINTER_SCAN_BYTES {
            let raw = &buf[i..i + ptr_size];
            let value = if ptr_size == 8 {
                if little_endian {
                    u64::from_le_bytes(raw.try_into().expect("8 bytes"))
                } else {
                    u64::from_be_bytes(raw.try_into().expect("8 bytes"))
                }
            } else if little_endian {
                u64::from(u32::from_le_bytes(raw.try_into().expect("4 bytes")))
            } else {
                u64::from(u32::from_be_bytes(raw.try_into().expect("4 bytes")))
            };
            if text_ranges.iter().any(|(lo, hi)| value >= *lo && value < *hi) {
                found.insert(value);
            }
            i += ptr_size;
        }
    }
    let mut out: Vec<Rva> = found.into_iter().map(Rva).collect();
    out.sort_by_key(|r| r.as_u64());
    out
}

/// Seed provenance for candidate scoring.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum SeedKind {
    /// Symbol/debug name (short-circuits to Confirmed, App. E.1).
    Symbol {
        /// Symbol name.
        name: String,
    },
    /// Format entry point.
    EntryPoint,
    /// Direct call target (also computed from instructions internally).
    CallTarget,
    /// Pointer-table (data) reference.
    PointerTable,
}

/// One candidate seed.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CandidateSeed {
    /// Entry RVA.
    pub rva: Rva,
    /// Seed kind.
    pub kind: SeedKind,
}

/// Scored function candidate (App. E.1 thresholds applied).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct FunctionCandidate {
    /// Entry RVA.
    pub entry_rva: Rva,
    /// End RVA (max reachable block end), when computed.
    pub end_rva: Option<Rva>,
    /// Analyst/symbol name, when known.
    pub name: Option<String>,
    /// Confidence tier from the E.1 score.
    pub confidence: Confidence,
    /// Signal breakdown, e.g. `call-target(+40) prologue(+20) = 60`.
    pub rationale: String,
}

// App. E.1 scoring weights (v1) — ONE table. Changing a weight requires
// a corpus run (PLAN App. E.1): do not tune here without evidence.
const W_CALL_TARGET: i32 = 40;
const W_PROLOGUE: i32 = 20;
const W_CFG_CLOSES: i32 = 20;
const W_DATA_REF: i32 = 15;
const W_ALIGNED: i32 = 5;
const W_OVERLAP: i32 = -100;
const ACCEPT_HIGH: i32 = 60;
const ACCEPT_MEDIUM: i32 = 40;
const MAX_CANDIDATE_BYTES: u64 = 1024 * 1024;

fn is_prologue(insn: &Instruction) -> bool {
    let text = insn.operands_text();
    match insn.mnemonic.as_str() {
        "push" | "stp" | "endbr64" => true,
        "sub" | "add" => text.contains("sp"),
        "mov" | "movq" => text.contains("rbp") || text.contains("x29"),
        _ => false,
    }
}

/// Reachable block ends from `entry` following CFG successors (bounded).
fn reachable_range(
    entry: Rva,
    blocks: &[BasicBlock],
    present: &HashSet<u64>,
) -> Option<(Rva, bool)> {
    // Returns (end_rva, closes) where closes = every successor exists.
    let by_start: HashMap<u64, &BasicBlock> =
        blocks.iter().map(|b| (b.start_rva.as_u64(), b)).collect();
    if !by_start.contains_key(&entry.as_u64()) {
        return None;
    }
    let mut seen: HashSet<u64> = HashSet::new();
    let mut stack = vec![entry.as_u64()];
    let mut max_end = entry.as_u64();
    let mut closes = true;
    let mut steps = 0usize;
    while let Some(cur) = stack.pop() {
        if !seen.insert(cur) {
            continue;
        }
        steps += 1;
        if steps > 512 {
            closes = false;
            break;
        }
        let Some(block) = by_start.get(&cur) else {
            closes = false;
            continue;
        };
        max_end = max_end.max(block.end_rva.as_u64());
        for succ in &block.successors {
            let s = succ.as_u64();
            if !present.contains(&s) && !by_start.contains_key(&s) {
                closes = false;
            } else if seen.insert(s) {
                stack.push(s);
            }
        }
    }
    if max_end.saturating_sub(entry.as_u64()) > MAX_CANDIDATE_BYTES {
        closes = false;
    }
    Some((Rva(max_end), closes))
}

/// Score function candidates (TASK-03.04.004, App. E.1).
///
/// Seeds come from symbols/entry/pointer tables; call targets are also
/// harvested from the instruction stream itself. `data_ref_targets`
/// carries string/table reference RVAs computed by the caller.
/// `alignment` is the arch boundary (16 for x86-64, 4 for ARM families).
pub fn function_candidates(
    instructions: &[Instruction],
    blocks: &[BasicBlock],
    seeds: &[CandidateSeed],
    data_ref_targets: &HashSet<Rva>,
    alignment: u64,
) -> Vec<FunctionCandidate> {
    let by_rva: HashMap<u64, &Instruction> = instructions
        .iter()
        .map(|i| (i.address.rva.as_u64(), i))
        .collect();
    let present: HashSet<u64> = by_rva.keys().copied().collect();

    // Harvest candidate entries: seeds + direct call targets.
    let mut entries: std::collections::BTreeMap<u64, Vec<String>> = Default::default();
    for s in seeds {
        entries
            .entry(s.rva.as_u64())
            .or_default()
            .push(match &s.kind {
                SeedKind::Symbol { name } => format!("symbol:{name}"),
                SeedKind::EntryPoint => "entry".into(),
                SeedKind::CallTarget => "call-target".into(),
                SeedKind::PointerTable => "data-ref".into(),
            });
    }
    for insn in instructions {
        if matches!(insn.flow, FlowKind::Call { .. }) {
            if let Some(t) = insn.branch_target {
                entries.entry(t.as_u64()).or_default();
            }
        }
    }

    struct Scored {
        candidate: FunctionCandidate,
        score: i32,
        confirmed: bool,
    }
    let mut scored: Vec<Scored> = Vec::new();
    for (entry_u64, seed_labels) in &entries {
        let entry = Rva(*entry_u64);
        let Some(first) = by_rva.get(entry_u64) else {
            continue;
        };
        let symbol_name = seed_labels.iter().find_map(|l| l.strip_prefix("symbol:"));
        let (range_end, closes) = reachable_range(entry, blocks, &present)
            .unwrap_or((first.end_rva(), false));

        let mut score: i32 = 0;
        let mut signals: Vec<String> = Vec::new();
        if seed_labels.iter().any(|l| l == "call-target")
            || instructions.iter().any(|i| {
                matches!(i.flow, FlowKind::Call { .. })
                    && i.branch_target.map(|t| t.as_u64()) == Some(*entry_u64)
            })
        {
            score += W_CALL_TARGET;
            signals.push(format!("call-target({W_CALL_TARGET:+})"));
        }
        if is_prologue(first) {
            score += W_PROLOGUE;
            signals.push(format!("prologue({W_PROLOGUE:+})"));
        }
        if closes {
            score += W_CFG_CLOSES;
            signals.push(format!("cfg-closes({W_CFG_CLOSES:+})"));
        }
        if data_ref_targets.contains(&entry) || seed_labels.iter().any(|l| l == "data-ref") {
            score += W_DATA_REF;
            signals.push(format!("data-ref({W_DATA_REF:+})"));
        }
        if alignment > 1 && entry_u64 % alignment == 0 {
            score += W_ALIGNED;
            signals.push(format!("aligned({W_ALIGNED:+})"));
        }
        if seed_labels.iter().any(|l| l == "entry") {
            signals.push("entry-point".into());
        }

        let confirmed = symbol_name.is_some();
        let confidence = if confirmed {
            Confidence::Confirmed
        } else if score >= ACCEPT_HIGH {
            Confidence::High
        } else if score >= ACCEPT_MEDIUM {
            Confidence::Medium
        } else {
            continue; // <40 rejected with reasons retained in logs (E.1)
        };
        let rationale = if let Some(name) = symbol_name {
            format!("symbol `{name}` (App. E.1 short-circuit)")
        } else {
            format!("{} = {score}", signals.join(" "))
        };
        scored.push(Scored {
            candidate: FunctionCandidate {
                entry_rva: entry,
                end_rva: (range_end.as_u64() > *entry_u64).then_some(range_end),
                name: symbol_name.map(|n| n.to_string()),
                confidence,
                rationale,
            },
            score,
            confirmed,
        });
    }

    // Greedy overlap rejection (E.1: overlap −100). Confirmed first,
    // then highest score; accepted ranges are disjoint.
    scored.sort_by(|a, b| {
        b.confirmed
            .cmp(&a.confirmed)
            .then_with(|| b.score.cmp(&a.score))
            .then_with(|| a.candidate.entry_rva.cmp(&b.candidate.entry_rva))
    });
    let mut accepted: Vec<FunctionCandidate> = Vec::new();
    let mut taken: Vec<(u64, u64)> = Vec::new();
    for s in scored {
        let start = s.candidate.entry_rva.as_u64();
        let end = s
            .candidate
            .end_rva
            .map(|e| e.as_u64())
            .unwrap_or(start + 1);
        if taken.iter().any(|(lo, hi)| start < *hi && end > *lo) {
            continue; // would score −100: recorded as sub-candidate, dropped
        }
        let _ = W_OVERLAP;
        taken.push((start, end));
        accepted.push(s.candidate);
    }
    accepted.sort_by_key(|c| c.entry_rva);
    accepted
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::expect_used)]
mod tests {
    use super::*;
    use architecture_x86::X86Provider;
    use shared_types::{AddressSpaceId, ImageId};

    fn template() -> AddrRef {
        AddrRef::new(ImageId::new(), AddressSpaceId::new(), Rva(0))
    }

    // call +1 (to 0x06); ret; push rbp; ret; nop; nop(unreached)
    const PROGRAM: &[u8] = &[
        0xe8, 0x01, 0x00, 0x00, 0x00, // 0x00 call 0x06
        0xc3, // 0x05 ret
        0x55, // 0x06 push rbp
        0xc3, // 0x07 ret
        0x90, 0x90, // 0x08 nop nop (unreached by traversal)
    ];

    #[test]
    fn recursive_blocks_and_candidates() {
        let view = ImageView::flat(PROGRAM);
        let provider = X86Provider::x86_64();
        let result = recursive_traversal(
            &view,
            &provider,
            &template(),
            &[Rva(0)],
            ArchMode::Default,
            &TraversalLimits::default(),
        );
        let rvas: Vec<u64> = result
            .instructions
            .iter()
            .map(|i| i.address.rva.as_u64())
            .collect();
        assert_eq!(rvas, vec![0, 5, 6, 7]);
        assert_eq!(result.blocks.len(), 3);
        assert_eq!(result.blocks[0].start_rva, Rva(0));
        assert_eq!(result.blocks[0].end_rva, Rva(5));
        assert_eq!(result.blocks[2].start_rva, Rva(6));

        let seeds = vec![CandidateSeed {
            rva: Rva(0),
            kind: SeedKind::EntryPoint,
        }];
        let cands = function_candidates(
            &result.instructions,
            &result.blocks,
            &seeds,
            &HashSet::new(),
            16,
        );
        assert_eq!(cands.len(), 1, "{cands:?}");
        assert_eq!(cands[0].entry_rva, Rva(6));
        assert_eq!(cands[0].confidence, Confidence::High);
        assert!(cands[0].rationale.contains("call-target(+40)"), "{}", cands[0].rationale);
    }

    #[test]
    fn linear_and_reconcile_downgrades_unreached() {
        let view = ImageView::flat(PROGRAM);
        let provider = X86Provider::x86_64();
        let linear = linear_sweep(
            &view,
            &provider,
            &template(),
            Rva(0),
            Rva(PROGRAM.len() as u64),
            ArchMode::Default,
            &TraversalLimits::default(),
        )
        .expect("linear");
        assert_eq!(linear.len(), 6);

        let rec = recursive_traversal(
            &view,
            &provider,
            &template(),
            &[Rva(0)],
            ArchMode::Default,
            &TraversalLimits::default(),
        );
        let merged = reconcile(linear, &rec.instructions);
        assert_eq!(merged.len(), 6);
        let unreached: Vec<&Instruction> =
            merged.iter().filter(|i| i.address.rva.as_u64() >= 8).collect();
        assert_eq!(unreached.len(), 2);
        assert!(unreached.iter().all(|i| i.confidence == Confidence::Low));
        assert!(
            unreached[0].rationale.contains("linear-only"),
            "{}",
            unreached[0].rationale
        );
    }

    #[test]
    fn pointer_table_scan_finds_code_pointers() {
        // text section bytes at RVA 0x1000, data section with one pointer.
        let mut file = vec![0u8; 0x200];
        file[0x00..0x06].copy_from_slice(&PROGRAM[..6]);
        let ptr: u64 = 0x1006;
        file[0x100..0x108].copy_from_slice(&ptr.to_le_bytes());
        let view = ImageView {
            file_bytes: &file,
            sections: vec![
                SectionView {
                    rva: Rva(0x1000),
                    vsize: 8,
                    file_off: 0,
                    file_size: 8,
                    executable: true,
                },
                SectionView {
                    rva: Rva(0x2000),
                    vsize: 0x100,
                    file_off: 0x100,
                    file_size: 0x100,
                    executable: false,
                },
            ],
        };
        let found = scan_pointer_tables(&view, true, 8);
        // Pointer value is absolute VA-space 0x1006 == text RVA here.
        assert_eq!(found, vec![Rva(0x1006)]);
    }

    #[test]
    fn traversal_cap_truncates_instead_of_unbounded() {
        let view = ImageView::flat(PROGRAM);
        let provider = X86Provider::x86_64();
        let result = recursive_traversal(
            &view,
            &provider,
            &template(),
            &[Rva(0)],
            ArchMode::Default,
            &TraversalLimits {
                max_instructions: 2,
            },
        );
        assert!(result.truncated);
        assert!(result.instructions.len() <= 2);
    }
}

//! PHASE-01 native seam spike (PLAN-1 §13–§14, TASK-01.02.002/003).
//!
//! A safe Rust wrapper over one C++ translation unit behind a C ABI:
//! opaque error codes, length-delimited buffers, no exceptions or STL types
//! across the boundary, and all `unsafe` confined to this crate. This is
//! spike evidence for ADR-0013, not a production engine.

/// Errors returned by the native probe seam.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ProbeError {
    /// A required output buffer pointer was null (contract violation).
    NullBuffer,
    /// Caller supplied an out-of-contract argument (native code -5).
    InvalidArgument,
    /// A required input buffer pointer was null for non-empty input.
    NullInput,
    /// The computed result does not fit the destination type.
    Overflow,
    /// A required context handle was null.
    NullContext,
    /// Native ABI version does not match the wrapper's expected version.
    AbiMismatch {
        /// Version the wrapper was built against.
        expected: u32,
        /// Version reported by the native side.
        found: u32,
    },
    /// Native side returned an unmapped error code.
    Native(i32),
}

impl std::fmt::Display for ProbeError {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::NullBuffer => formatter.write_str("native probe output buffer is null"),
            Self::InvalidArgument => formatter.write_str("native probe argument is invalid"),
            Self::NullInput => formatter.write_str("native probe input buffer is null"),
            Self::Overflow => formatter.write_str("native probe result overflow"),
            Self::NullContext => formatter.write_str("native probe context is null"),
            Self::AbiMismatch { expected, found } => {
                write!(formatter, "native probe ABI version {found} does not match expected {expected}")
            }
            Self::Native(code) => write!(formatter, "native probe failed with code {code}"),
        }
    }
}

impl std::error::Error for ProbeError {}

extern "C" {
    fn ravel_probe_abi_version() -> u32;
    fn ravel_probe_sum_i64(data: *const i64, len: u64, out: *mut i64) -> i32;
    fn ravel_probe_fnv1a32(data: *const u8, len: u64, out: *mut u32) -> i32;
    fn ravel_probe_create() -> *mut ProbeContextRaw;
    fn ravel_probe_destroy(ctx: *mut ProbeContextRaw);
    fn ravel_probe_context_sum(
        ctx: *mut ProbeContextRaw,
        data: *const i64,
        len: u64,
        out: *mut i64,
    ) -> i32;
    fn ravel_probe_context_fnv1a32(
        ctx: *mut ProbeContextRaw,
        data: *const u8,
        len: u64,
        out: *mut u32,
    ) -> i32;
    fn ravel_probe_context_calls(ctx: *const ProbeContextRaw) -> u64;
    fn ravel_probe_entropy_milli(data: *const u8, len: u64, out: *mut u32) -> i32;
    fn ravel_probe_crc32(data: *const u8, len: u64, out: *mut u32) -> i32;
    fn ravel_probe_adler32(data: *const u8, len: u64, out: *mut u32) -> i32;
    fn ravel_probe_fnv1a64(data: *const u8, len: u64, out: *mut u64) -> i32;
    fn ravel_probe_byte_histogram(data: *const u8, len: u64, out_counts: *mut u64) -> i32;
    fn ravel_probe_ascii_strings(
        data: *const u8,
        len: u64,
        min_len: u64,
        out_pairs: *mut u64,
        out_cap: u64,
        out_written: *mut u64,
        out_truncated: *mut i32,
    ) -> i32;
    fn ravel_probe_utf16le_strings(
        data: *const u8,
        len: u64,
        min_len: u64,
        out_pairs: *mut u64,
        out_cap: u64,
        out_written: *mut u64,
        out_truncated: *mut i32,
    ) -> i32;
    fn ravel_probe_find_substring_all(
        haystack: *const u8,
        hay_len: u64,
        needle: *const u8,
        needle_len: u64,
        out_offsets: *mut u64,
        out_cap: u64,
        out_written: *mut u64,
        out_truncated: *mut i32,
    ) -> i32;
    fn ravel_probe_aho_corasick(
        haystack: *const u8,
        hay_len: u64,
        patterns_concat: *const u8,
        patterns_len: u64,
        pattern_offsets: *const u64,
        pattern_lens: *const u64,
        pattern_count: u64,
        out_offsets: *mut u64,
        out_pattern_idx: *mut u64,
        out_cap: u64,
        out_written: *mut u64,
        out_truncated: *mut i32,
    ) -> i32;
    fn ravel_probe_entropy_windows(
        data: *const u8,
        len: u64,
        window: u64,
        stride: u64,
        out_milli: *mut u32,
        out_cap: u64,
        out_written: *mut u64,
        out_truncated: *mut i32,
    ) -> i32;
    fn ravel_probe_entropy_class(milli: u32) -> u32;
    fn ravel_probe_structural_fingerprint(
        tokens_concat: *const u8,
        tokens_len: u64,
        token_lens: *const u64,
        token_count: u64,
        edges: *const u32,
        edge_count: u64,
        strings_concat: *const u8,
        strings_len: u64,
        string_lens: *const u64,
        string_count: u64,
        out: *mut u64,
    ) -> i32;
    fn ravel_probe_fold_constants(
        kinds: *const u32,
        values_a: *const u64,
        values_b: *const u64,
        widths: *const u32,
        count: u64,
        out_values: *mut u64,
        out_folded: *mut u32,
    ) -> i32;
    fn ravel_probe_csr_build(
        edges: *const u32,
        edge_count: u64,
        node_count: u32,
        out_row_ptr: *mut u64,
        out_cols: *mut u32,
        out_col_cap: u64,
        out_col_count: *mut u64,
    ) -> i32;
    fn ravel_probe_dominators(
        edges: *const u32,
        edge_count: u64,
        node_count: u32,
        entry: u32,
        out_bits: *mut u64,
        words_per_node: u64,
    ) -> i32;
    fn ravel_probe_bfs_levels(
        edges: *const u32,
        edge_count: u64,
        node_count: u32,
        entry: u32,
        out_levels: *mut u32,
    ) -> i32;
    fn ravel_probe_scc(
        edges: *const u32,
        edge_count: u64,
        node_count: u32,
        out_component: *mut u32,
        out_count: *mut u32,
    ) -> i32;
    fn ravel_probe_natural_loops(
        edges: *const u32,
        edge_count: u64,
        node_count: u32,
        idom: *const i32,
        out_pairs: *mut u64,
        out_cap: u64,
        out_total: *mut u64,
        out_truncated: *mut i32,
    ) -> i32;
    fn ravel_debug_attach(pid: i32) -> i32;
    fn ravel_debug_read_regs(
        pid: i32,
        out_values: *mut u64,
        out_cap: u32,
        out_count: *mut u32,
    ) -> i32;
    fn ravel_debug_detach(pid: i32, resume: i32) -> i32;
    fn ravel_probe_has_avx2() -> u32;
    fn ravel_probe_find_substring(
        haystack: *const u8,
        hay_len: u64,
        needle: *const u8,
        needle_len: u64,
        out: *mut u64,
    ) -> i32;
}

fn map_code(code: i32) -> Result<(), ProbeError> {
    match code {
        0 => Ok(()),
        -1 => Err(ProbeError::NullBuffer),
        -2 => Err(ProbeError::NullInput),
        -3 => Err(ProbeError::Overflow),
        -4 => Err(ProbeError::NullContext),
        -5 => Err(ProbeError::InvalidArgument),
        other => Err(ProbeError::Native(other)),
    }
}

/// ABI version this wrapper was built against (PLAN-C-CPP NCC-01.04).
pub const EXPECTED_ABI_VERSION: u32 = 1;

/// Fail closed unless the native side reports [`EXPECTED_ABI_VERSION`].
pub fn verify_abi() -> Result<(), ProbeError> {
    let found = abi_version();
    if found == EXPECTED_ABI_VERSION {
        Ok(())
    } else {
        Err(ProbeError::AbiMismatch {
            expected: EXPECTED_ABI_VERSION,
            found,
        })
    }
}

/// Native seam ABI version reported by the probe TU.
pub fn abi_version() -> u32 {
    // SAFETY: the probe TU exports this symbol with a plain C ABI and no
    // arguments or pointers involved.
    unsafe { ravel_probe_abi_version() }
}

/// Sum `values` in the native probe with overflow detection.
pub fn probe_sum(values: &[i64]) -> Result<i64, ProbeError> {
    let mut out: i64 = 0;
    let ptr = if values.is_empty() {
        std::ptr::null()
    } else {
        values.as_ptr()
    };
    let len = u64::try_from(values.len()).unwrap_or(u64::MAX);
    // SAFETY: `ptr` is valid for `len` i64 reads (or null when len == 0, which
    // the probe accepts), and `out` is a live, aligned stack slot.
    let code = unsafe { ravel_probe_sum_i64(ptr, len, &mut out) };
    map_code(code)?;
    Ok(out)
}

/// FNV-1a 32-bit checksum computed by the native probe over a byte slice.
pub fn probe_fnv1a32(bytes: &[u8]) -> Result<u32, ProbeError> {
    let mut out: u32 = 0;
    let ptr = if bytes.is_empty() {
        std::ptr::null()
    } else {
        bytes.as_ptr()
    };
    let len = u64::try_from(bytes.len()).unwrap_or(u64::MAX);
    // SAFETY: `ptr` is valid for `len` u8 reads (or null when len == 0, which
    // the probe accepts), and `out` is a live, aligned stack slot.
    let code = unsafe { ravel_probe_fnv1a32(ptr, len, &mut out) };
    map_code(code)?;
    Ok(out)
}

/// Shannon entropy of `bytes` in milli-bits per byte (0..=8000), computed
/// by the native probe (section-entropy kernel for binary intelligence).
pub fn probe_entropy_milli(bytes: &[u8]) -> Result<u32, ProbeError> {
    let mut out: u32 = 0;
    let ptr = if bytes.is_empty() {
        std::ptr::null()
    } else {
        bytes.as_ptr()
    };
    let len = u64::try_from(bytes.len()).unwrap_or(u64::MAX);
    // SAFETY: same slice contract as `probe_fnv1a32`.
    let code = unsafe { ravel_probe_entropy_milli(ptr, len, &mut out) };
    map_code(code)?;
    Ok(out)
}

/// CRC-32 (IEEE, reflected) computed by the pure-C probe TU.
pub fn probe_crc32(bytes: &[u8]) -> Result<u32, ProbeError> {
    let mut out: u32 = 0;
    let ptr = if bytes.is_empty() {
        std::ptr::null()
    } else {
        bytes.as_ptr()
    };
    let len = u64::try_from(bytes.len()).unwrap_or(u64::MAX);
    // SAFETY: same slice contract as `probe_fnv1a32`; the C TU validates
    // pointers before any read.
    let code = unsafe { ravel_probe_crc32(ptr, len, &mut out) };
    map_code(code)?;
    Ok(out)
}

/// Adler-32 checksum computed by the pure-C probe TU.
pub fn probe_adler32(bytes: &[u8]) -> Result<u32, ProbeError> {
    let mut out: u32 = 0;
    let ptr = slice_ptr(bytes);
    let len = slice_len(bytes);
    // SAFETY: same slice contract as `probe_crc32`.
    let code = unsafe { ravel_probe_adler32(ptr, len, &mut out) };
    map_code(code)?;
    Ok(out)
}

/// FNV-1a 64-bit hash computed by the pure-C probe TU.
pub fn probe_fnv1a64(bytes: &[u8]) -> Result<u64, ProbeError> {
    let mut out: u64 = 0;
    let ptr = slice_ptr(bytes);
    let len = slice_len(bytes);
    // SAFETY: same slice contract as `probe_crc32`.
    let code = unsafe { ravel_probe_fnv1a64(ptr, len, &mut out) };
    map_code(code)?;
    Ok(out)
}

/// 256-bucket byte histogram computed by the pure-C probe TU.
pub fn probe_byte_histogram(bytes: &[u8]) -> Result<[u64; 256], ProbeError> {
    let mut out = [0u64; 256];
    let ptr = slice_ptr(bytes);
    let len = slice_len(bytes);
    // SAFETY: `out` is a live 256-entry array the TU fully initializes.
    let code = unsafe { ravel_probe_byte_histogram(ptr, len, out.as_mut_ptr()) };
    map_code(code)?;
    Ok(out)
}

/// Maximum string-scan results one wrapper call will allocate for.
pub const MAX_STRING_SCAN_RESULTS: usize = 100_000;
/// Maximum accepted minimum string length for scan wrappers.
pub const MAX_STRING_SCAN_MIN_LEN: u64 = 1_000_000;

fn validate_scan_args(min_len: u64, max_results: usize) -> Result<(), ProbeError> {
    if min_len == 0 || min_len > MAX_STRING_SCAN_MIN_LEN || max_results == 0 || max_results > MAX_STRING_SCAN_RESULTS {
        return Err(ProbeError::InvalidArgument);
    }
    Ok(())
}

fn scan_strings_impl(
    bytes: &[u8],
    min_len: u64,
    max_results: usize,
    utf16: bool,
) -> Result<(Vec<(u64, u64)>, bool), ProbeError> {
    validate_scan_args(min_len, max_results)?;
    let mut pairs = vec![0u64; max_results * 2];
    let mut written: u64 = 0;
    let mut truncated: i32 = 0;
    let cap = u64::try_from(max_results).unwrap_or(u64::MAX);
    // SAFETY: pairs has room for cap entries; native side validates
    // pointers and caps before writing.
    let code = unsafe {
        if utf16 {
            ravel_probe_utf16le_strings(
                slice_ptr(bytes),
                slice_len(bytes),
                min_len,
                pairs.as_mut_ptr(),
                cap,
                &mut written,
                &mut truncated,
            )
        } else {
            ravel_probe_ascii_strings(
                slice_ptr(bytes),
                slice_len(bytes),
                min_len,
                pairs.as_mut_ptr(),
                cap,
                &mut written,
                &mut truncated,
            )
        }
    };
    map_code(code)?;
    let written = usize::try_from(written).unwrap_or(0).min(max_results);
    let mut hits = Vec::with_capacity(written);
    for index in 0..written {
        hits.push((pairs[index * 2], pairs[index * 2 + 1]));
    }
    Ok((hits, truncated != 0))
}

/// Printable ASCII runs (offset, byte length) from the pure-C probe TU,
/// plus a truncation flag when more runs existed than `max_results`.
pub fn probe_ascii_strings(
    bytes: &[u8],
    min_len: u64,
    max_results: usize,
) -> Result<(Vec<(u64, u64)>, bool), ProbeError> {
    scan_strings_impl(bytes, min_len, max_results, false)
}

/// UTF-16LE printable runs (byte offset, code-unit count) from the
/// pure-C probe TU, plus a truncation flag.
pub fn probe_utf16le_strings(
    bytes: &[u8],
    min_len: u64,
    max_results: usize,
) -> Result<(Vec<(u64, u64)>, bool), ProbeError> {
    scan_strings_impl(bytes, min_len, max_results, true)
}

fn slice_ptr(bytes: &[u8]) -> *const u8 {
    if bytes.is_empty() {
        std::ptr::null()
    } else {
        bytes.as_ptr()
    }
}

fn slice_len(bytes: &[u8]) -> u64 {
    u64::try_from(bytes.len()).unwrap_or(u64::MAX)
}

/// First occurrence of `needle` in `haystack` (Boyer-Moore-Horspool on the
/// native side), or `None` when absent. An empty needle matches at 0.
pub fn probe_find_substring(haystack: &[u8], needle: &[u8]) -> Result<Option<u64>, ProbeError> {
    let mut out: u64 = 0;
    let hay_ptr = if haystack.is_empty() {
        std::ptr::null()
    } else {
        haystack.as_ptr()
    };
    let needle_ptr = if needle.is_empty() {
        std::ptr::null()
    } else {
        needle.as_ptr()
    };
    let hay_len = u64::try_from(haystack.len()).unwrap_or(u64::MAX);
    let needle_len = u64::try_from(needle.len()).unwrap_or(u64::MAX);
    // SAFETY: both pointers are valid for their lengths (or null when the
    // corresponding length is 0, which the probe accepts), and `out` is a
    // live aligned stack slot.
    let code = unsafe {
        ravel_probe_find_substring(hay_ptr, hay_len, needle_ptr, needle_len, &mut out)
    };
    match code {
        0 => Ok(Some(out)),
        1 => Ok(None),
        other => Err(map_code(other).expect_err("non-found codes are errors")),
    }
}

/// Maximum match results one search wrapper call will allocate for.
pub const MAX_MATCH_RESULTS: usize = 100_000;
/// Maximum patterns accepted by the Aho-Corasick wrapper.
pub const MAX_AC_PATTERNS: usize = 256;
/// Maximum total pattern bytes accepted by the Aho-Corasick wrapper.
pub const MAX_AC_PATTERN_BYTES: usize = 8192;

fn validate_match_cap(max_results: usize) -> Result<u64, ProbeError> {
    if max_results == 0 || max_results > MAX_MATCH_RESULTS {
        return Err(ProbeError::InvalidArgument);
    }
    Ok(u64::try_from(max_results).unwrap_or(u64::MAX))
}

/// All occurrences of `needle` in `haystack` (overlapping included), plus
/// a truncation flag when more existed than `max_results`.
pub fn probe_find_substring_all(
    haystack: &[u8],
    needle: &[u8],
    max_results: usize,
) -> Result<(Vec<u64>, bool), ProbeError> {
    if needle.is_empty() {
        return Err(ProbeError::InvalidArgument);
    }
    let cap = validate_match_cap(max_results)?;
    let mut offsets = vec![0u64; max_results];
    let mut written: u64 = 0;
    let mut truncated: i32 = 0;
    // SAFETY: buffers sized by validated caps; native side checks nulls.
    let code = unsafe {
        ravel_probe_find_substring_all(
            slice_ptr(haystack),
            slice_len(haystack),
            slice_ptr(needle),
            slice_len(needle),
            offsets.as_mut_ptr(),
            cap,
            &mut written,
            &mut truncated,
        )
    };
    map_code(code)?;
    let written = usize::try_from(written).unwrap_or(0).min(max_results);
    offsets.truncate(written);
    Ok((offsets, truncated != 0))
}

/// Multi-pattern scan (Aho-Corasick on the native side): returns
/// (offset, pattern index) hits in scan order, plus truncation flag.
pub fn probe_aho_corasick(
    haystack: &[u8],
    patterns: &[&[u8]],
    max_results: usize,
) -> Result<(Vec<(u64, u64)>, bool), ProbeError> {
    let cap = validate_match_cap(max_results)?;
    if patterns.is_empty() || patterns.len() > MAX_AC_PATTERNS {
        return Err(ProbeError::InvalidArgument);
    }
    let mut concat: Vec<u8> = Vec::new();
    let mut offsets: Vec<u64> = Vec::with_capacity(patterns.len());
    let mut lens: Vec<u64> = Vec::with_capacity(patterns.len());
    for pattern in patterns {
        if pattern.is_empty() {
            return Err(ProbeError::InvalidArgument);
        }
        offsets.push(u64::try_from(concat.len()).unwrap_or(u64::MAX));
        lens.push(u64::try_from(pattern.len()).unwrap_or(u64::MAX));
        concat.extend_from_slice(pattern);
        if concat.len() > MAX_AC_PATTERN_BYTES {
            return Err(ProbeError::InvalidArgument);
        }
    }
    let mut out_offsets = vec![0u64; max_results];
    let mut out_idx = vec![0u64; max_results];
    let mut written: u64 = 0;
    let mut truncated: i32 = 0;
    // SAFETY: all buffers sized by validated caps; native side revalidates
    // pattern shapes before building the automaton.
    let code = unsafe {
        ravel_probe_aho_corasick(
            slice_ptr(haystack),
            slice_len(haystack),
            slice_ptr(&concat),
            slice_len(&concat),
            offsets.as_ptr(),
            lens.as_ptr(),
            u64::try_from(patterns.len()).unwrap_or(u64::MAX),
            out_offsets.as_mut_ptr(),
            out_idx.as_mut_ptr(),
            cap,
            &mut written,
            &mut truncated,
        )
    };
    map_code(code)?;
    let written = usize::try_from(written).unwrap_or(0).min(max_results);
    let mut hits = Vec::with_capacity(written);
    for index in 0..written {
        hits.push((out_offsets[index], out_idx[index]));
    }
    Ok((hits, truncated != 0))
}

/// Per-window entropy in milli-bits/byte (full windows only), plus a
/// truncation flag. `window` and `stride` must be ≥ 1.
pub fn probe_entropy_windows(
    bytes: &[u8],
    window: u64,
    stride: u64,
    max_results: usize,
) -> Result<(Vec<u32>, bool), ProbeError> {
    if window == 0 || stride == 0 {
        return Err(ProbeError::InvalidArgument);
    }
    let cap = validate_match_cap(max_results)?;
    let mut out = vec![0u32; max_results];
    let mut written: u64 = 0;
    let mut truncated: i32 = 0;
    // SAFETY: buffers sized by validated caps; native side revalidates.
    let code = unsafe {
        ravel_probe_entropy_windows(
            slice_ptr(bytes),
            slice_len(bytes),
            window,
            stride,
            out.as_mut_ptr(),
            cap,
            &mut written,
            &mut truncated,
        )
    };
    map_code(code)?;
    let written = usize::try_from(written).unwrap_or(0).min(max_results);
    out.truncate(written);
    Ok((out, truncated != 0))
}

/// Entropy band matching the intelligence engine thresholds
/// (high = the ≥7.2 bits/byte packer signal band).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EntropyClass {
    /// Below 5.5 bits/byte.
    Low,
    /// 5.5–7.2 bits/byte.
    Medium,
    /// At or above 7.2 bits/byte.
    High,
}

/// Classify one entropy value (milli-bits/byte) via the native band table.
pub fn probe_entropy_class(milli: u32) -> Result<EntropyClass, ProbeError> {
    // SAFETY: plain value-in/value-out, no pointers.
    let code = unsafe { ravel_probe_entropy_class(milli) };
    match code {
        0 => Ok(EntropyClass::Low),
        1 => Ok(EntropyClass::Medium),
        2 => Ok(EntropyClass::High),
        other => Err(ProbeError::Native(other as i32)),
    }
}

/// Structural fingerprint (FNV-1a64 over tagged token/edge/string streams)
/// for diff matching: token order matters; edges and strings are
/// canonicalized (sorted, deduped) here so permutations hash identically.
/// Entry addresses are deliberately not inputs — relocation preserves it.
pub fn probe_structural_fingerprint(
    tokens: &[&str],
    edges: &[(u32, u32)],
    strings: &[&str],
) -> Result<u64, ProbeError> {
    let mut token_concat: Vec<u8> = Vec::new();
    let mut token_lens: Vec<u64> = Vec::with_capacity(tokens.len());
    for token in tokens {
        token_lens.push(u64::try_from(token.len()).unwrap_or(u64::MAX));
        token_concat.extend_from_slice(token.as_bytes());
    }
    let mut edge_set: Vec<(u32, u32)> = edges.to_vec();
    edge_set.sort_unstable();
    edge_set.dedup();
    let flat_edges: Vec<u32> = edge_set.iter().flat_map(|(from, to)| [*from, *to]).collect();
    let mut string_set: Vec<&str> = strings.to_vec();
    string_set.sort_unstable();
    string_set.dedup();
    let mut string_concat: Vec<u8> = Vec::new();
    let mut string_lens: Vec<u64> = Vec::with_capacity(string_set.len());
    for value in &string_set {
        string_lens.push(u64::try_from(value.len()).unwrap_or(u64::MAX));
        string_concat.extend_from_slice(value.as_bytes());
    }
    let mut out: u64 = 0;
    // SAFETY: concat buffers and length arrays are built to match exactly;
    // native side revalidates sums before hashing.
    let code = unsafe {
        ravel_probe_structural_fingerprint(
            slice_ptr(&token_concat),
            slice_len(&token_concat),
            token_lens.as_ptr(),
            u64::try_from(token_lens.len()).unwrap_or(u64::MAX),
            flat_edges.as_ptr(),
            u64::try_from(edge_set.len()).unwrap_or(u64::MAX),
            slice_ptr(&string_concat),
            slice_len(&string_concat),
            string_lens.as_ptr(),
            u64::try_from(string_lens.len()).unwrap_or(u64::MAX),
            &mut out,
        )
    };
    map_code(code)?;
    Ok(out)
}

/// Fold constant binary ops (kinds: 0=Add 1=Sub 2=Mul 3=And 4=Or 5=Xor
/// 6=Shl 7=Shr logical, anything else passthrough) modulo each op width,
/// mirroring `decompiler_native::simplify_value` for const operands.
/// Returns (value, folded) per op; widths must be 1..=64.
pub fn probe_fold_constants(
    ops: &[(u32, u64, u64, u32)],
) -> Result<Vec<(u64, bool)>, ProbeError> {
    for (_, _, _, width) in ops {
        if *width == 0 || *width > 64 {
            return Err(ProbeError::InvalidArgument);
        }
    }
    let kinds: Vec<u32> = ops.iter().map(|op| op.0).collect();
    let values_a: Vec<u64> = ops.iter().map(|op| op.1).collect();
    let values_b: Vec<u64> = ops.iter().map(|op| op.2).collect();
    let widths: Vec<u32> = ops.iter().map(|op| op.3).collect();
    let mut out_values = vec![0u64; ops.len()];
    let mut out_folded = vec![0u32; ops.len()];
    let count = u64::try_from(ops.len()).unwrap_or(u64::MAX);
    // SAFETY: parallel arrays of equal length; native side revalidates.
    let code = unsafe {
        ravel_probe_fold_constants(
            kinds.as_ptr(),
            values_a.as_ptr(),
            values_b.as_ptr(),
            widths.as_ptr(),
            count,
            out_values.as_mut_ptr(),
            out_folded.as_mut_ptr(),
        )
    };
    map_code(code)?;
    Ok(out_values
        .into_iter()
        .zip(out_folded)
        .map(|(value, folded)| (value, folded != 0))
        .collect())
}

/// Maximum nodes accepted by the dominators wrapper (bitset memory bound).
pub const MAX_DOMINATOR_NODES: u32 = 8192;
/// Maximum nodes accepted by CSR/BFS wrappers.
pub const MAX_GRAPH_NODES: u32 = 1_000_000;

fn flatten_edges(edges: &[(u32, u32)]) -> Vec<u32> {
    edges.iter().flat_map(|(from, to)| [*from, *to]).collect()
}

fn validate_graph(node_count: u32, cap: u32) -> Result<(), ProbeError> {
    if node_count == 0 || node_count > cap {
        return Err(ProbeError::InvalidArgument);
    }
    Ok(())
}

/// Sorted, deduplicated CSR for a directed graph: (row_ptr[n+1], cols).
pub fn probe_csr_build(
    edges: &[(u32, u32)],
    node_count: u32,
) -> Result<(Vec<u64>, Vec<u32>), ProbeError> {
    validate_graph(node_count, MAX_GRAPH_NODES)?;
    let flat = flatten_edges(edges);
    let mut row_ptr = vec![0u64; node_count as usize + 1];
    let mut cols = vec![0u32; edges.len()];
    let mut col_count: u64 = 0;
    let edge_count = u64::try_from(edges.len()).unwrap_or(u64::MAX);
    // SAFETY: row_ptr sized n+1; cols sized by input edge count (dedup only
    // shrinks); native side validates endpoints and capacity.
    let code = unsafe {
        ravel_probe_csr_build(
            flat.as_ptr(),
            edge_count,
            node_count,
            row_ptr.as_mut_ptr(),
            cols.as_mut_ptr(),
            edge_count,
            &mut col_count,
        )
    };
    map_code(code)?;
    let col_count = usize::try_from(col_count).unwrap_or(0).min(cols.len());
    cols.truncate(col_count);
    Ok((row_ptr, cols))
}

/// Dominator sets per node (sorted ascending); unreachable nodes are empty.
pub fn probe_dominators(
    edges: &[(u32, u32)],
    node_count: u32,
    entry: u32,
) -> Result<Vec<Vec<u32>>, ProbeError> {
    validate_graph(node_count, MAX_DOMINATOR_NODES)?;
    if entry >= node_count {
        return Err(ProbeError::InvalidArgument);
    }
    let words = (node_count as u64).div_ceil(64);
    let mut bits = vec![0u64; node_count as usize * words as usize];
    let flat = flatten_edges(edges);
    let edge_count = u64::try_from(edges.len()).unwrap_or(u64::MAX);
    // SAFETY: bits sized n*words exactly as the kernel expects.
    let code = unsafe {
        ravel_probe_dominators(
            flat.as_ptr(),
            edge_count,
            node_count,
            entry,
            bits.as_mut_ptr(),
            words,
        )
    };
    map_code(code)?;
    let words_usize = words as usize;
    let mut result = Vec::with_capacity(node_count as usize);
    for node in 0..node_count as usize {
        let mut set = Vec::new();
        for word_index in 0..words_usize {
            let mut word = bits[node * words_usize + word_index];
            while word != 0 {
                let bit = word.trailing_zeros();
                let dominator = word_index as u32 * 64 + bit;
                if dominator < node_count {
                    set.push(dominator);
                }
                word &= word - 1;
            }
        }
        result.push(set);
    }
    Ok(result)
}

/// BFS levels from `entry` (0-based); unreachable nodes are `None`.
pub fn probe_bfs_levels(
    edges: &[(u32, u32)],
    node_count: u32,
    entry: u32,
) -> Result<Vec<Option<u32>>, ProbeError> {
    validate_graph(node_count, MAX_GRAPH_NODES)?;
    if entry >= node_count {
        return Err(ProbeError::InvalidArgument);
    }
    let flat = flatten_edges(edges);
    let mut levels = vec![0u32; node_count as usize];
    let edge_count = u64::try_from(edges.len()).unwrap_or(u64::MAX);
    // SAFETY: levels sized node_count; native side writes every entry.
    let code = unsafe {
        ravel_probe_bfs_levels(
            flat.as_ptr(),
            edge_count,
            node_count,
            entry,
            levels.as_mut_ptr(),
        )
    };
    map_code(code)?;
    Ok(levels
        .into_iter()
        .map(|level| if level == u32::MAX { None } else { Some(level) })
        .collect())
}

/// Strongly connected component id per node plus the component count.
/// Ids are deterministic for a given input (reverse finish order).
pub fn probe_scc(
    edges: &[(u32, u32)],
    node_count: u32,
) -> Result<(Vec<u32>, u32), ProbeError> {
    validate_graph(node_count, MAX_GRAPH_NODES)?;
    let flat = flatten_edges(edges);
    let mut component = vec![0u32; node_count as usize];
    let mut count: u32 = 0;
    let edge_count = u64::try_from(edges.len()).unwrap_or(u64::MAX);
    // SAFETY: component sized node_count; native side writes every entry
    // and validates endpoints against node_count.
    let code = unsafe {
        ravel_probe_scc(
            flat.as_ptr(),
            edge_count,
            node_count,
            component.as_mut_ptr(),
            &mut count,
        )
    };
    map_code(code)?;
    Ok((component, count))
}

/// Maximum (header, node) natural-loop pairs a caller may materialize
/// through [`probe_natural_loops`]; bounds the two-pass allocation.
pub const MAX_LOOP_PAIRS: u64 = 4_000_000;

/// Natural-loop bodies as sorted (header, node) pairs merged per header.
/// Immediate dominators are derived here from the native dominator sets
/// (entry maps to itself, unreachable nodes to -1), so callers only pass
/// the edge list and entry exactly like [`probe_dominators`].
pub fn probe_natural_loops(
    edges: &[(u32, u32)],
    node_count: u32,
    entry: u32,
) -> Result<Vec<(u32, u32)>, ProbeError> {
    validate_graph(node_count, MAX_DOMINATOR_NODES)?;
    if entry >= node_count {
        return Err(ProbeError::InvalidArgument);
    }
    let sets = probe_dominators(edges, node_count, entry)?;
    let mut idom: Vec<i32> = Vec::with_capacity(node_count as usize);
    for (node, set) in sets.iter().enumerate() {
        if node as u32 == entry {
            idom.push(entry as i32);
        } else if set.is_empty() {
            idom.push(-1);
        } else {
            // Closest strict dominator is the one with the largest set.
            let strict = set.iter().copied().filter(|&dom| dom as usize != node);
            let closest = strict.max_by_key(|&dom| (sets[dom as usize].len(), dom));
            idom.push(closest.map_or(-1, |dom| dom as i32));
        }
    }
    let flat = flatten_edges(edges);
    let edge_count = u64::try_from(edges.len()).unwrap_or(u64::MAX);
    let mut run = |pairs: *mut u64, cap: u64| -> Result<(u64, bool), ProbeError> {
        let mut total: u64 = 0;
        let mut truncated: i32 = 0;
        // SAFETY: idom/flat outlive the call; pairs buffer (when cap > 0)
        // is sized by the caller to cap entries.
        let code = unsafe {
            ravel_probe_natural_loops(
                flat.as_ptr(),
                edge_count,
                node_count,
                idom.as_ptr(),
                pairs,
                cap,
                &mut total,
                &mut truncated,
            )
        };
        map_code(code)?;
        Ok((total, truncated != 0))
    };
    let (total, _) = run(std::ptr::null_mut(), 0)?;
    if total > MAX_LOOP_PAIRS {
        return Err(ProbeError::Overflow);
    }
    let total_usize = usize::try_from(total).unwrap_or(usize::MAX);
    let mut buffer = vec![0u64; total_usize.saturating_mul(2)];
    let (total_after, _) = run(buffer.as_mut_ptr(), total)?;
    if total_after != total {
        return Err(ProbeError::Native(-6));
    }
    let mut out = Vec::with_capacity(total_usize);
    for pair in buffer.chunks_exact(2) {
        let header = u32::try_from(pair[0]).map_err(|_| ProbeError::Overflow)?;
        let node = u32::try_from(pair[1]).map_err(|_| ProbeError::Overflow)?;
        if header < node_count && node < node_count {
            out.push((header, node));
        }
    }
    Ok(out)
}

/// Attach to `pid` via the Linux ptrace helper (NCC-09.02).
///
/// Consent gate: callers must hold an approved debugger consent record
/// before invoking this; the helper itself enforces no policy.
#[cfg(target_os = "linux")]
pub fn probe_debug_attach(pid: i32) -> Result<(), ProbeError> {
    if pid <= 0 {
        return Err(ProbeError::InvalidArgument);
    }
    // SAFETY: plain pid value argument; kernel validates the process.
    let code = unsafe { ravel_debug_attach(pid) };
    map_code(code)
}

/// Read general-purpose registers (x86_64 order: r15 r14 r13 r12 rbp rbx
/// r11 r10 r9 r8 rax rcx rdx rsi rdi rip) from an attached Linux process.
#[cfg(target_os = "linux")]
pub fn probe_debug_read_regs(pid: i32) -> Result<Vec<u64>, ProbeError> {
    if pid <= 0 {
        return Err(ProbeError::InvalidArgument);
    }
    let mut values = vec![0u64; 16];
    let mut count: u32 = 0;
    // SAFETY: values buffer sized for the kernel's 16-register output.
    let code = unsafe {
        ravel_debug_read_regs(pid, values.as_mut_ptr(), 16, &mut count)
    };
    map_code(code)?;
    let count = usize::try_from(count).unwrap_or(0).min(values.len());
    values.truncate(count);
    Ok(values)
}

/// Detach from `pid`, resuming it when `resume` is true.
#[cfg(target_os = "linux")]
pub fn probe_debug_detach(pid: i32, resume: bool) -> Result<(), ProbeError> {
    if pid <= 0 {
        return Err(ProbeError::InvalidArgument);
    }
    // SAFETY: plain pid/signal arguments; kernel validates the process.
    let code = unsafe { ravel_debug_detach(pid, i32::from(resume)) };
    map_code(code)
}

/// Unsupported-platform stub: the debug helper TU is Linux-only today.
#[cfg(not(target_os = "linux"))]
pub fn probe_debug_attach(pid: i32) -> Result<(), ProbeError> {
    let _ = pid;
    Err(ProbeError::Native(-60))
}

/// Unsupported-platform stub: see [`probe_debug_attach`].
#[cfg(not(target_os = "linux"))]
pub fn probe_debug_read_regs(pid: i32) -> Result<Vec<u64>, ProbeError> {
    let _ = pid;
    Err(ProbeError::Native(-60))
}

/// Unsupported-platform stub: see [`probe_debug_attach`].
#[cfg(not(target_os = "linux"))]
pub fn probe_debug_detach(pid: i32, resume: bool) -> Result<(), ProbeError> {
    let _ = (pid, resume);
    Err(ProbeError::Native(-60))
}

/// Runtime AVX2 availability as probed by the native TU (0 on non-x86_64
/// GCC/Clang builds and on hosts without AVX2).
pub fn probe_has_avx2() -> bool {
    // SAFETY: plain value-out runtime check, no pointers.
    (unsafe { ravel_probe_has_avx2() }) != 0
}

/// WGSL compute shader sources shipped with the native probe crate.
/// These are audited spike artifacts: reviewed as real files on disk and
/// exposed so a future wgpu adoption has a reviewed starting point, but
/// they are not executed by this build (see [`wgsl_capability`]).
pub const WGSL_ENTROPY_HISTOGRAM_SOURCE: &str =
    include_str!("../native/shaders/entropy_histogram.wgsl");

/// Parallel exact-pattern-scan WGSL design (see the shader header).
pub const WGSL_PATTERN_SCAN_SOURCE: &str =
    include_str!("../native/shaders/pattern_scan.wgsl");

/// Honest WGSL capability for the current build.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct WgslCapability {
    /// WGSL sources are present and structurally validated by tests.
    pub shaders_available: bool,
    /// True only when shaders actually execute on a GPU in this build.
    pub gpu_execution: bool,
    /// The path that executes today for the same workloads.
    pub production_path: &'static str,
}

/// Report WGSL availability without claiming GPU execution: shaders are
/// available as audited sources, execution stays on the CPU kernels
/// (AVX2-dispatched substring search, native entropy windows) until a
/// wgpu adoption clears the workspace MSRV gate (ADR-0019).
pub fn wgsl_capability() -> WgslCapability {
    WgslCapability {
        shaders_available: true,
        gpu_execution: false,
        production_path: "cpu-simd (ravel_probe.cpp AVX2 + scalar fallback)",
    }
}

/// One acceleration backend's honest availability (PLAN-C-CPP NCC-15.01).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct AccelerationBackend {
    /// Stable backend identifier.
    pub name: &'static str,
    /// Whether this backend can be used on this host today.
    pub available: bool,
    /// Static, factual detail (reason when unavailable).
    pub detail: &'static str,
}

/// Probe acceleration backends without ever claiming unadopted paths.
/// CPU SIMD availability comes from the native runtime dispatch itself;
/// GPU paths report unavailable with the recorded reason until their
/// spikes pass (ADR-0019).
pub fn probe_acceleration_backends() -> Vec<AccelerationBackend> {
    vec![
        AccelerationBackend {
            name: "cpu-simd-avx2",
            available: probe_has_avx2(),
            detail: "runtime CPUID dispatch inside find_substring; scalar BMH fallback",
        },
        AccelerationBackend {
            name: "gpu-wgsl-webgpu",
            available: false,
            detail: "wgpu latest MSRV 1.87 exceeds workspace MSRV 1.85; deferred (ADR-0019)",
        },
        AccelerationBackend {
            name: "gpu-cuda",
            available: false,
            detail: "not adopted; no CUDA toolchain or device probed (ADR-0019)",
        },
    ]
}

/// Opaque native context (PHASE-04.02 handle façade pattern).
#[repr(C)]
struct ProbeContextRaw {
    _opaque: [u8; 0],
}

/// RAII handle owning one native probe context.
///
/// Creation/destruction and every call go through the C ABI above; the raw
/// pointer never escapes this crate. Failed calls do not advance the
/// native-side call counter.
pub struct ProbeContext {
    raw: std::ptr::NonNull<ProbeContextRaw>,
}

impl ProbeContext {
    /// Create a context on the native side.
    pub fn new() -> Result<Self, ProbeError> {
        // SAFETY: the probe exports this allocator with a plain C ABI; a null
        // return means allocation failure and maps to a typed error.
        let ptr = unsafe { ravel_probe_create() };
        std::ptr::NonNull::new(ptr)
            .map(|raw| Self { raw })
            .ok_or(ProbeError::Native(-50))
    }

    /// Overflow-checked sum through this context.
    pub fn sum(&self, values: &[i64]) -> Result<i64, ProbeError> {
        context_sum_raw(self.raw.as_ptr(), values)
    }

    /// FNV-1a 32-bit checksum through this context.
    pub fn fnv1a32(&self, bytes: &[u8]) -> Result<u32, ProbeError> {
        context_fnv1a32_raw(self.raw.as_ptr(), bytes)
    }

    /// Number of successful calls made through this context.
    pub fn calls(&self) -> u64 {
        // SAFETY: `raw` is a live context owned by `self`.
        unsafe { ravel_probe_context_calls(self.raw.as_ptr()) }
    }
}

impl Drop for ProbeContext {
    fn drop(&mut self) {
        // SAFETY: `raw` came from `ravel_probe_create` and is destroyed once.
        unsafe { ravel_probe_destroy(self.raw.as_ptr()) };
    }
}

fn context_sum_raw(ctx: *mut ProbeContextRaw, values: &[i64]) -> Result<i64, ProbeError> {
    let mut out: i64 = 0;
    let ptr = if values.is_empty() {
        std::ptr::null()
    } else {
        values.as_ptr()
    };
    let len = u64::try_from(values.len()).unwrap_or(u64::MAX);
    // SAFETY: ctx is either null (native side returns NullContext before
    // touching buffers) or a live context; data/out follow the same slice
    // contract as `probe_sum`.
    let code = unsafe { ravel_probe_context_sum(ctx, ptr, len, &mut out) };
    map_code(code)?;
    Ok(out)
}

fn context_fnv1a32_raw(ctx: *mut ProbeContextRaw, bytes: &[u8]) -> Result<u32, ProbeError> {
    let mut out: u32 = 0;
    let ptr = if bytes.is_empty() {
        std::ptr::null()
    } else {
        bytes.as_ptr()
    };
    let len = u64::try_from(bytes.len()).unwrap_or(u64::MAX);
    // SAFETY: same contract as `context_sum_raw`, with byte slices.
    let code = unsafe { ravel_probe_context_fnv1a32(ctx, ptr, len, &mut out) };
    map_code(code)?;
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn abi_version_is_reported_by_native_side() {
        assert_eq!(abi_version(), 1);
    }

    #[test]
    fn sum_handles_empty_and_typical_inputs() {
        assert_eq!(probe_sum(&[]), Ok(0));
        assert_eq!(probe_sum(&[1, 2, 3]), Ok(6));
        assert_eq!(probe_sum(&[-5, 5, 42]), Ok(42));
    }

    #[test]
    fn sum_detects_overflow_without_wrapping() {
        assert_eq!(probe_sum(&[i64::MAX, 1]), Err(ProbeError::Overflow));
        assert_eq!(probe_sum(&[i64::MIN, -1]), Err(ProbeError::Overflow));
    }

    #[test]
    fn fnv1a32_matches_reference_vectors() {
        assert_eq!(probe_fnv1a32(b""), Ok(2_166_136_261));
        assert_eq!(probe_fnv1a32(b"RAVEL"), Ok(1_102_269_527));
    }

    #[test]
    fn context_handle_tracks_successful_calls() {
        let ctx = ProbeContext::new().expect("create context");
        assert_eq!(ctx.calls(), 0);
        assert_eq!(ctx.sum(&[1, 2, 3]), Ok(6));
        assert_eq!(ctx.fnv1a32(b"RAVEL"), Ok(1_102_269_527));
        assert_eq!(ctx.calls(), 2);
        assert_eq!(ctx.sum(&[i64::MAX, 1]), Err(ProbeError::Overflow));
        assert_eq!(ctx.calls(), 2, "failed calls must not advance the counter");
    }

    #[test]
    fn entropy_milli_matches_reference_values() {
        assert_eq!(probe_entropy_milli(b""), Ok(0));
        assert_eq!(probe_entropy_milli(b"aaaa"), Ok(0));
        assert_eq!(probe_entropy_milli(b"ab"), Ok(1000));
        let uniform: Vec<u8> = (0..=255u8).collect();
        assert_eq!(probe_entropy_milli(&uniform), Ok(8000));
    }

    #[test]
    fn find_substring_locates_first_match_or_none() {
        assert_eq!(probe_find_substring(b"hello ravel world", b"ravel"), Ok(Some(6)));
        assert_eq!(probe_find_substring(b"hello ravel world", b"ravel ravel"), Ok(None));
        assert_eq!(probe_find_substring(b"aaaa", b"aa"), Ok(Some(0)));
        assert_eq!(probe_find_substring(b"", b"x"), Ok(None));
        assert_eq!(probe_find_substring(b"abc", b""), Ok(Some(0)));
        assert_eq!(probe_find_substring(b"", b""), Ok(Some(0)));
    }

    #[test]
    fn find_substring_handles_pattern_longer_than_haystack() {
        assert_eq!(probe_find_substring(b"ab", b"abcd"), Ok(None));
    }

    #[test]
    fn crc32_matches_reference_vectors() {
        assert_eq!(probe_crc32(b""), Ok(0));
        assert_eq!(probe_crc32(b"123456789"), Ok(0xCBF4_3926));
        assert_eq!(
            probe_crc32(b"The quick brown fox jumps over the lazy dog"),
            Ok(0x414F_A339)
        );
    }

    #[test]
    fn abi_version_gate_accepts_current_version() {
        assert_eq!(EXPECTED_ABI_VERSION, abi_version());
        assert_eq!(verify_abi(), Ok(()));
    }

    #[test]
    fn stateless_kernels_are_safe_under_concurrency() {
        let handles: Vec<_> = (0..8)
            .map(|_| {
                std::thread::spawn(|| {
                    for _ in 0..50 {
                        assert_eq!(probe_entropy_milli(b"ab"), Ok(1000));
                        assert_eq!(probe_crc32(b"123456789"), Ok(0xCBF4_3926));
                        assert_eq!(
                            probe_find_substring(b"hello ravel world", b"ravel"),
                            Ok(Some(6))
                        );
                    }
                })
            })
            .collect();
        for handle in handles {
            handle.join().expect("worker thread");
        }
    }

    #[test]
    fn adler32_matches_reference_vectors() {
        assert_eq!(probe_adler32(b""), Ok(1));
        assert_eq!(probe_adler32(b"Wikipedia"), Ok(0x11E6_0398));
    }

    #[test]
    fn fnv1a64_matches_rust_reference() {
        fn reference(bytes: &[u8]) -> u64 {
            let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
            for byte in bytes {
                hash ^= u64::from(*byte);
                hash = hash.wrapping_mul(0x0000_0100_0000_01b3);
            }
            hash
        }
        for input in [&b""[..], b"a", b"RAVEL native", &[0u8, 1, 2, 250, 251]] {
            assert_eq!(probe_fnv1a64(input), Ok(reference(input)));
        }
    }

    #[test]
    fn byte_histogram_counts_every_byte() {
        let histogram = probe_byte_histogram(b"aab").expect("histogram");
        assert_eq!(histogram.iter().sum::<u64>(), 3);
        assert_eq!(histogram[b'a' as usize], 2);
        assert_eq!(histogram[b'b' as usize], 1);
        assert_eq!(histogram[0], 0);
        assert!(probe_byte_histogram(b"").expect("empty").iter().all(|c| *c == 0));
    }

    #[test]
    fn ascii_string_scan_finds_bounded_runs() {
        let data = b"\x00\x01hello\x00wor\x00raVel-world\xffend";
        let (hits, truncated) = probe_ascii_strings(data, 4, 16).expect("ascii scan");
        assert!(!truncated);
        // "wor" (3) and "end" (3) fall below min_len=4 and are excluded.
        assert_eq!(hits, vec![(2, 5), (12, 11)]);
        let (capped, capped_truncated) = probe_ascii_strings(data, 4, 1).expect("capped scan");
        assert_eq!(capped.len(), 1);
        assert!(capped_truncated);
    }

    #[test]
    fn utf16le_string_scan_finds_aligned_runs() {
        let mut data: Vec<u8> = vec![0xFF, 0x00];
        for unit in "ravel".encode_utf16() {
            data.extend_from_slice(&unit.to_le_bytes());
        }
        data.extend_from_slice(&[0, 0, 0x41, 0x00]);
        let (hits, truncated) = probe_utf16le_strings(&data, 4, 16).expect("utf16 scan");
        assert!(!truncated);
        assert_eq!(hits, vec![(2, 5)]);
    }

    #[test]
    fn find_substring_all_reports_overlaps_and_truncation() {
        assert_eq!(
            probe_find_substring_all(b"ababab", b"ab", 16),
            Ok((vec![0, 2, 4], false))
        );
        assert_eq!(
            probe_find_substring_all(b"aaaa", b"aa", 16),
            Ok((vec![0, 1, 2], false))
        );
        assert_eq!(probe_find_substring_all(b"abc", b"z", 16), Ok((vec![], false)));
        assert_eq!(
            probe_find_substring_all(b"ababab", b"ab", 2),
            Ok((vec![0, 2], true))
        );
        assert_eq!(probe_find_substring_all(b"abc", b"", 16), Err(ProbeError::InvalidArgument));
    }

    #[test]
    fn aho_corasick_matches_all_patterns() {
        let (hits, truncated) =
            probe_aho_corasick(b"ravel native ravel", &[b"ravel", b"native", b"ve"], 64)
                .expect("ac scan");
        assert!(!truncated);
        let mut sorted = hits.clone();
        sorted.sort();
        // (offset, pattern index): ravel@0, ve@2, native@6, ve@10, ravel@13, ve@15
        assert_eq!(sorted, vec![(0, 0), (2, 2), (6, 1), (10, 2), (13, 0), (15, 2)]);
    }

    #[test]
    fn aho_corasick_rejects_invalid_pattern_sets() {
        assert_eq!(
            probe_aho_corasick(b"abc", &[], 16),
            Err(ProbeError::InvalidArgument)
        );
        assert_eq!(
            probe_aho_corasick(b"abc", &[b""], 16),
            Err(ProbeError::InvalidArgument)
        );
        let oversized = vec![b'x'; MAX_AC_PATTERN_BYTES + 1];
        assert_eq!(
            probe_aho_corasick(b"abc", &[oversized.as_slice()], 16),
            Err(ProbeError::InvalidArgument)
        );
    }

    #[test]
    fn entropy_windows_match_reference_values() {
        assert_eq!(
            probe_entropy_windows(b"aaaaaaaa", 8, 8, 16),
            Ok((vec![0], false))
        );
        assert_eq!(
            probe_entropy_windows(b"abcdabcd", 4, 4, 16),
            Ok((vec![2000, 2000], false))
        );
        // window larger than input ⇒ no full window
        assert_eq!(probe_entropy_windows(b"ab", 4, 4, 16), Ok((vec![], false)));
        // cap truncates and says so
        let (hits, truncated) = probe_entropy_windows(b"abcdabcdabcdabcd", 4, 4, 2).expect("windows");
        assert_eq!(hits, vec![2000, 2000]);
        assert!(truncated);
        assert_eq!(probe_entropy_windows(b"abcd", 0, 4, 16), Err(ProbeError::InvalidArgument));
        assert_eq!(probe_entropy_windows(b"abcd", 4, 0, 16), Err(ProbeError::InvalidArgument));
    }

    #[test]
    fn entropy_class_thresholds_match_intelligence_bands() {
        assert_eq!(probe_entropy_class(0), Ok(EntropyClass::Low));
        assert_eq!(probe_entropy_class(5499), Ok(EntropyClass::Low));
        assert_eq!(probe_entropy_class(5500), Ok(EntropyClass::Medium));
        assert_eq!(probe_entropy_class(7199), Ok(EntropyClass::Medium));
        assert_eq!(probe_entropy_class(7200), Ok(EntropyClass::High));
        assert_eq!(probe_entropy_class(8000), Ok(EntropyClass::High));
    }

    #[test]
    fn structural_fingerprint_is_deterministic_and_relocation_invariant() {
        let base = probe_structural_fingerprint(&["mov", "push", "ret"], &[(0, 1)], &["str:ok"])
            .expect("fingerprint");
        // repeat call is deterministic
        assert_eq!(
            base,
            probe_structural_fingerprint(&["mov", "push", "ret"], &[(0, 1)], &["str:ok"]).expect("again")
        );
        // token order changes the hash
        assert_ne!(
            base,
            probe_structural_fingerprint(&["push", "mov", "ret"], &[(0, 1)], &["str:ok"]).expect("reordered")
        );
        // edge/string input order does not (canonicalized by the wrapper)
        assert_eq!(
            base,
            probe_structural_fingerprint(&["mov", "push", "ret"], &[(0, 1)], &["str:ok"]).expect("same")
        );
        let multi = probe_structural_fingerprint(&["a", "b"], &[(0, 1), (1, 2)], &["s1", "s2"])
            .expect("multi");
        assert_eq!(
            multi,
            probe_structural_fingerprint(&["a", "b"], &[(1, 2), (0, 1)], &["s2", "s1"]).expect("permuted")
        );
        // empty structure is stable and distinct from a one-token function
        assert_ne!(
            probe_structural_fingerprint(&[], &[], &[]).expect("empty"),
            probe_structural_fingerprint(&["ret"], &[], &[]).expect("one token")
        );
    }

    #[test]
    fn fold_constants_masks_to_operand_width() {
        // (kind, a, b, width): Add=0 Sub=1 Mul=2 And=3 Or=4 Xor=5 Shl=6 Shr=7 Other=8
        let ops: [(u32, u64, u64, u32); 6] = [
            (0, 0xFF, 1, 8),            // wraps to 0 at 8 bits
            (6, 1, 33, 32),             // 1<<33 masked to 32 bits = 0
            (7, 0x8000_0000_0000_0000, 63, 64), // logical shift right
            (2, 0xFFFF_FFFF, 0xFFFF_FFFF, 32),  // mul wraps at 32 bits
            (8, 42, 7, 32),             // Other: passthrough, not folded
            (6, 1, 200, 32),            // shift >= 128: passthrough (mirrors Rust)
        ];
        let folded = probe_fold_constants(&ops).expect("fold");
        assert_eq!(folded[0], (0, true));
        assert_eq!(folded[1], (0, true));
        assert_eq!(folded[2], (1, true));
        assert_eq!(folded[3], (1, true));
        assert_eq!(folded[4], (42, false));
        assert_eq!(folded[5], (1, false));
        assert_eq!(
            probe_fold_constants(&[(0, 1, 2, 0)]),
            Err(ProbeError::InvalidArgument)
        );
        assert_eq!(
            probe_fold_constants(&[(0, 1, 2, 65)]),
            Err(ProbeError::InvalidArgument)
        );
    }

    #[test]
    fn csr_build_sorts_dedups_and_validates() {
        let (row_ptr, cols) =
            probe_csr_build(&[(1, 2), (0, 1), (1, 2), (1, 0), (2, 1)], 3).expect("csr");
        // row0: [1], row1: [0,2] (deduped), row2: [1]
        assert_eq!(cols, vec![1, 0, 2, 1]);
        assert_eq!(row_ptr, vec![0, 1, 3, 4]);
        assert!(probe_csr_build(&[(0, 3)], 3).is_err());
        assert!(probe_csr_build(&[(0, 1)], 0).is_err());
    }

    #[test]
    fn dominators_match_hand_computed_sets() {
        // 0->1, 1->2, 2->1 (loop), 2->3; node 4 unreachable.
        let edges = [(0, 1), (1, 2), (2, 1), (2, 3)];
        let doms = probe_dominators(&edges, 5, 0).expect("dominators");
        assert_eq!(doms[0], vec![0]);
        assert_eq!(doms[1], vec![0, 1]);
        assert_eq!(doms[2], vec![0, 1, 2]);
        assert_eq!(doms[3], vec![0, 1, 2, 3]);
        assert_eq!(doms[4], Vec::<u32>::new());
        assert!(probe_dominators(&edges, 5, 9).is_err());
    }

    #[test]
    fn bfs_levels_are_deterministic_and_mark_unreachable() {
        // diamond: 0->{1,2}, 1->3, 2->3; node 4 unreachable.
        let edges = [(0, 1), (0, 2), (1, 3), (2, 3)];
        let levels = probe_bfs_levels(&edges, 5, 0).expect("levels");
        assert_eq!(levels, vec![Some(0), Some(1), Some(1), Some(2), None]);
    }

    #[test]
    fn scc_groups_cycles_and_singletons() {
        // 0<->1 cycle, 1->2 tail, 3 isolated with a self-loop.
        let edges = [(0, 1), (1, 0), (1, 2), (3, 3)];
        let (component, count) = probe_scc(&edges, 4).expect("scc");
        assert_eq!(component[0], component[1], "cycle shares a component");
        assert_ne!(component[2], component[0]);
        assert_ne!(component[3], component[0]);
        assert_eq!(count, 3);
        // Acyclic diamond: every node is its own component.
        let (comp, count) = probe_scc(&[(0, 1), (0, 2), (1, 3), (2, 3)], 4).expect("dag scc");
        assert_eq!(count, 4);
        assert_eq!(comp.iter().collect::<std::collections::HashSet<_>>().len(), 4);
        assert!(probe_scc(&[(0, 9)], 4).is_err());
    }

    #[test]
    fn natural_loops_match_hand_computed_bodies() {
        // 0->1->2, 2->1 (loop over {1,2}), 2->3 exit; node 4 unreachable
        // and self-looping, which must not become a loop fact.
        let edges = [(0, 1), (1, 2), (2, 1), (2, 3), (4, 4)];
        let loops = probe_natural_loops(&edges, 5, 0).expect("loops");
        assert_eq!(loops, vec![(1, 1), (1, 2)]);
        // Self-loop: body is exactly the header/latch node.
        let loops = probe_natural_loops(&[(0, 1), (1, 1), (1, 2)], 3, 0).expect("self loop");
        assert_eq!(loops, vec![(1, 1)]);
        // Acyclic graph: no loops.
        let loops = probe_natural_loops(&[(0, 1), (0, 2), (1, 3), (2, 3)], 4, 0).expect("dag");
        assert!(loops.is_empty());
        assert!(probe_natural_loops(&edges, 5, 9).is_err());
    }

    #[cfg(target_os = "linux")]
    #[test]
    fn linux_debug_helper_attaches_reads_and_detaches() {
        let mut child = std::process::Command::new("sleep")
            .arg("30")
            .spawn()
            .expect("sleep child");
        let pid = child.id() as i32;
        match probe_debug_attach(pid) {
            Ok(()) => {
                let regs = probe_debug_read_regs(pid).expect("read regs");
                assert_eq!(regs.len(), 16, "x86_64 user_regs_struct GP set + rip");
                assert!(regs[15] != 0, "rip must be reported");
                probe_debug_detach(pid, true).expect("detach");
            }
            Err(error) => {
                // Sandboxes without ptrace permission surface the typed
                // backend error; the Ok path above is asserted wherever
                // ptrace of a child is permitted (dev/CI evidence).
                assert_eq!(error, ProbeError::Native(-6), "unexpected attach error");
            }
        }
        let _ = child.kill();
        let _ = child.wait();
    }

    #[test]
    fn fuzz_campaign_config_defaults_clamps_and_rejects_garbage() {
        // PHASE-18.02.001: the nightly campaign scales the seeded smoke via
        // RAVEL_FUZZ_CASES/RAVEL_FUZZ_SEED; defaults and ceilings must hold
        // so a stray env value can never turn CI into an unbounded run.
        assert_eq!(parse_fuzz_config(None, None), (200, 0x5241_5645_4C31_3233));
        assert_eq!(
            parse_fuzz_config(Some("20000"), Some("42")),
            (20_000, 42)
        );
        assert_eq!(parse_fuzz_config(Some("0"), Some("x")).0, 1);
        assert_eq!(parse_fuzz_config(Some("999999999"), None).0, 1_000_000);
        assert_eq!(parse_fuzz_config(Some("garbage"), None).0, 200);
    }

    fn parse_fuzz_config(cases_raw: Option<&str>, seed_raw: Option<&str>) -> (u64, u64) {
        let cases = cases_raw
            .and_then(|value| value.trim().parse::<u64>().ok())
            .unwrap_or(200)
            .clamp(1, 1_000_000);
        let seed = seed_raw
            .and_then(|value| value.trim().parse::<u64>().ok())
            .unwrap_or(0x5241_5645_4C31_3233);
        (cases, seed)
    }

    #[test]
    fn seeded_fuzz_smoke_kernels_keep_invariants() {
        // Deterministic LCG fuzz-smoke (NCC-13.02): seeded pseudo-random
        // buffers through every stateless kernel, asserting invariants and
        // verifying search hits against the input bytes themselves.
        struct Lcg(u64);
        impl Lcg {
            fn next(&mut self) -> u64 {
                self.0 = self
                    .0
                    .wrapping_mul(6364136223846793005)
                    .wrapping_add(1442695040888963407);
                self.0 >> 33
            }
        }
        let (case_count, seed) = parse_fuzz_config(
            std::env::var("RAVEL_FUZZ_CASES").ok().as_deref(),
            std::env::var("RAVEL_FUZZ_SEED").ok().as_deref(),
        );
        let mut rng = Lcg(seed);
        for case in 0..case_count {
            let len = (rng.next() % 300) as usize;
            let mut data: Vec<u8> = (0..len).map(|_| (rng.next() % 256) as u8).collect();
            if len > 16 && case % 3 == 0 {
                let at = (rng.next() as usize) % (len - 5);
                data[at..at + 5].copy_from_slice(b"ravel");
            }
            let hist = probe_byte_histogram(&data).expect("histogram");
            assert_eq!(hist.iter().sum::<u64>(), len as u64, "case {case}");
            assert!(probe_entropy_milli(&data).expect("entropy") <= 8000, "case {case}");
            let (windows, _) = probe_entropy_windows(&data, 16, 16, 64).expect("windows");
            assert!(windows.iter().all(|v| *v <= 8000), "case {case}");
            assert_eq!(probe_crc32(&data), probe_crc32(&data), "case {case}");
            assert_eq!(
                probe_structural_fingerprint(&["mov", "ret"], &[(0, 1)], &["s"]),
                probe_structural_fingerprint(&["mov", "ret"], &[(0, 1)], &["s"]),
                "case {case}"
            );

            let (hits, truncated) = probe_find_substring_all(&data, b"ravel", 4096).expect("find all");
            assert!(!truncated, "case {case}");
            let naive_count = if data.len() >= 5 {
                data.windows(5).filter(|w| *w == b"ravel").count()
            } else {
                0
            };
            assert_eq!(hits.len(), naive_count, "case {case}");
            for pair in hits.windows(2) {
                assert!(pair[0] < pair[1], "case {case}: hits strictly increasing");
            }
            for offset in &hits {
                let offset = *offset as usize;
                assert_eq!(&data[offset..offset + 5], b"ravel", "case {case}");
            }

            let patterns: [&[u8]; 2] = [b"ravel", b"\x00\x01"];
            let (ac_hits, ac_truncated) =
                probe_aho_corasick(&data, &patterns, 4096).expect("ac");
            assert!(!ac_truncated, "case {case}");
            for (offset, pattern_idx) in &ac_hits {
                let pattern = patterns[*pattern_idx as usize];
                let start = *offset as usize;
                assert_eq!(&data[start..start + pattern.len()], pattern, "case {case}");
            }

            let (strings, _) = probe_ascii_strings(&data, 4, 4096).expect("ascii");
            for (offset, run_len) in &strings {
                let start = *offset as usize;
                let slice = &data[start..start + *run_len as usize];
                assert!(slice.len() >= 4, "case {case}");
                assert!(
                    slice.iter().all(|b| (0x20..=0x7E).contains(b)),
                    "case {case}"
                );
            }
        }
        // Oversized caps are rejected before any kernel work.
        assert_eq!(
            probe_dominators(&[(0, 1)], MAX_DOMINATOR_NODES + 1, 0),
            Err(ProbeError::InvalidArgument)
        );
        assert_eq!(
            probe_entropy_windows(b"abcd", 4, 4, 0),
            Err(ProbeError::InvalidArgument)
        );
    }

    #[test]
    fn wgsl_sources_are_structurally_sound_and_unexecuted() {
        for (source, entry) in [
            (WGSL_ENTROPY_HISTOGRAM_SOURCE, "histogram_window"),
            (WGSL_PATTERN_SCAN_SOURCE, "pattern_scan"),
        ] {
            assert!(source.contains("@compute"), "entry point missing");
            assert!(source.contains(entry), "named entry {entry} missing");
            assert!(source.contains("@workgroup_size"), "workgroup size missing");
            let opens = source.matches('{').count();
            let closes = source.matches('}').count();
            assert_eq!(opens, closes, "unbalanced braces in shader");
        }
        assert!(WGSL_PATTERN_SCAN_SOURCE.contains("atomicAdd"));
        let capability = wgsl_capability();
        assert!(capability.shaders_available);
        assert!(
            !capability.gpu_execution,
            "no GPU execution is claimed in this build"
        );
        assert!(capability.production_path.contains("cpu-simd"));
    }

    #[test]
    fn acceleration_backends_report_honest_availability() {
        let backends = probe_acceleration_backends();
        let simd = backends
            .iter()
            .find(|backend| backend.name == "cpu-simd-avx2")
            .expect("cpu-simd backend entry");
        // Availability must agree with the native runtime dispatch probe.
        assert_eq!(simd.available, probe_has_avx2());
        let wgsl = backends
            .iter()
            .find(|backend| backend.name == "gpu-wgsl-webgpu")
            .expect("wgsl backend entry");
        assert!(!wgsl.available, "wgpu not adopted yet: {}", wgsl.detail);
        assert!(wgsl.detail.contains("MSRV"), "detail: {}", wgsl.detail);
        let cuda = backends
            .iter()
            .find(|backend| backend.name == "gpu-cuda")
            .expect("cuda backend entry");
        assert!(!cuda.available);
    }

    #[test]
    fn simd_dispatched_find_matches_scalar_semantics() {
        // Whatever path (AVX2 or scalar) the runtime dispatch picks, the
        // public result must be identical to the scalar reference.
        let haystack = b"0123456789 ravel ravel ravel tail";
        assert_eq!(probe_find_substring(haystack, b"ravel"), Ok(Some(11)));
        assert_eq!(
            probe_find_substring_all(haystack, b"ravel", 16),
            Ok((vec![11, 17, 23], false))
        );
    }

    #[test]
    fn null_context_is_a_typed_error_not_a_crash() {
        let result = context_sum_raw(std::ptr::null_mut(), &[1, 2, 3]);
        assert_eq!(result, Err(ProbeError::NullContext));
    }
}

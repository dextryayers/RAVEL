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
    fn null_context_is_a_typed_error_not_a_crash() {
        let result = context_sum_raw(std::ptr::null_mut(), &[1, 2, 3]);
        assert_eq!(result, Err(ProbeError::NullContext));
    }
}

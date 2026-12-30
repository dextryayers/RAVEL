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
    fn null_context_is_a_typed_error_not_a_crash() {
        let result = context_sum_raw(std::ptr::null_mut(), &[1, 2, 3]);
        assert_eq!(result, Err(ProbeError::NullContext));
    }
}

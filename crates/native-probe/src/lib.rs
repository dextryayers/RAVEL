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
    /// Native side returned an unmapped error code.
    Native(i32),
}

impl std::fmt::Display for ProbeError {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::NullBuffer => formatter.write_str("native probe output buffer is null"),
            Self::NullInput => formatter.write_str("native probe input buffer is null"),
            Self::Overflow => formatter.write_str("native probe result overflow"),
            Self::Native(code) => write!(formatter, "native probe failed with code {code}"),
        }
    }
}

impl std::error::Error for ProbeError {}

extern "C" {
    fn ravel_probe_abi_version() -> u32;
    fn ravel_probe_sum_i64(data: *const i64, len: u64, out: *mut i64) -> i32;
    fn ravel_probe_fnv1a32(data: *const u8, len: u64, out: *mut u32) -> i32;
}

fn map_code(code: i32) -> Result<(), ProbeError> {
    match code {
        0 => Ok(()),
        -1 => Err(ProbeError::NullBuffer),
        -2 => Err(ProbeError::NullInput),
        -3 => Err(ProbeError::Overflow),
        other => Err(ProbeError::Native(other)),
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
}

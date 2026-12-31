//! String extraction (TASK-02.05.003, engine round 3): ASCII + UTF-16LE
//! runs of ≥4 characters from file-backed sections, with Shannon entropy.
//! Runs are located by the native pure-C scan kernels from
//! `native-probe` (`ravel_strings.c`) with the original Rust scan kept as
//! a fallback when the native call is unavailable or out of its bounded
//! envelope; both paths share the same LIMIT-checked push semantics.
//! Exceeding `max_strings` is a typed error, never a silent truncation.
//! Strings are *data about the file*, never executed and never trusted as
//! instructions (prompt-injection fencing is the AI layer's job, App. H.2).

use app_domain::{SectionRecord, StringRecord};
use shared_types::{ImageId, Limits, RavelError, Rva};

const MIN_CHARS: usize = 4;

fn entropy(bytes: &[u8]) -> f32 {
    if bytes.is_empty() {
        return 0.0;
    }
    if let Ok(milli) = native_probe::probe_entropy_milli(bytes) {
        return milli as f32 / 1000.0;
    }
    entropy_rust(bytes)
}

fn entropy_rust(bytes: &[u8]) -> f32 {
    if bytes.is_empty() {
        return 0.0;
    }
    let mut counts = [0u64; 256];
    for b in bytes {
        counts[*b as usize] += 1;
    }
    let len = bytes.len() as f64;
    let mut h = 0.0f64;
    for &c in &counts {
        if c > 0 {
            let p = c as f64 / len;
            h -= p * p.log2();
        }
    }
    h as f32
}

fn is_printable(b: u8) -> bool {
    (0x20..=0x7e).contains(&b)
}

/// Extract strings from every file-backed section of `file_bytes`.
pub fn extract_strings(
    file_bytes: &[u8],
    sections: &[SectionRecord],
    image_id: ImageId,
    limits: &Limits,
) -> Result<Vec<StringRecord>, RavelError> {
    let mut out: Vec<StringRecord> = Vec::new();
    for sec in sections {
        if sec.file_size == 0 {
            continue;
        }
        let start = sec.file_off as usize;
        let end = start.saturating_add(sec.file_size as usize);
        let Some(buf) = file_bytes.get(start..end.min(file_bytes.len())) else {
            continue;
        };
        if buf.is_empty() {
            continue;
        }
        extract_ascii(buf, sec, image_id, limits, &mut out)?;
        extract_utf16le(buf, sec, image_id, limits, &mut out)?;
    }
    out.sort_by(|a, b| (a.rva, a.len).cmp(&(b.rva, b.len)));
    Ok(out)
}

fn push_check(
    out: &mut Vec<StringRecord>,
    limits: &Limits,
    rec: StringRecord,
) -> Result<(), RavelError> {
    if out.len() as u64 >= limits.max_strings {
        return Err(RavelError::Limit {
            resource: "strings",
            limit: limits.max_strings,
            observed: out.len() as u64 + 1,
        });
    }
    out.push(rec);
    Ok(())
}

/// Native scan capacity: remaining slots plus one probe entry so an
/// overflow past `max_strings` is detectable as a typed LIMIT error
/// instead of a silent truncation. Returns None when the remaining
/// budget exceeds the native wrapper envelope (caller falls back).
fn scan_cap(limits: &Limits, out: &[StringRecord]) -> Option<usize> {
    let cap = (limits.max_strings as usize)
        .saturating_sub(out.len())
        .saturating_add(1);
    if cap <= native_probe::MAX_STRING_SCAN_RESULTS {
        Some(cap)
    } else {
        None
    }
}

fn limit_error(limits: &Limits) -> RavelError {
    RavelError::Limit {
        resource: "strings",
        limit: limits.max_strings,
        observed: limits.max_strings + 1,
    }
}

fn extract_ascii(
    buf: &[u8],
    sec: &SectionRecord,
    image_id: ImageId,
    limits: &Limits,
    out: &mut Vec<StringRecord>,
) -> Result<(), RavelError> {
    if let Some(cap) = scan_cap(limits, out) {
        if let Ok((runs, _truncated)) =
            native_probe::probe_ascii_strings(buf, MIN_CHARS as u64, cap)
        {
            if runs.len() >= cap {
                return Err(limit_error(limits));
            }
            for (offset, len) in runs {
                let start = offset as usize;
                let slice = &buf[start..start + len as usize];
                push_check(
                    out,
                    limits,
                    StringRecord {
                        image_id,
                        rva: Rva(sec.rva.as_u64() + offset),
                        len,
                        encoding: "ascii".into(),
                        text: String::from_utf8_lossy(slice).into_owned(),
                        entropy: entropy(slice),
                    },
                )?;
            }
            return Ok(());
        }
    }
    let mut i = 0usize;
    while i < buf.len() {
        if !is_printable(buf[i]) {
            i += 1;
            continue;
        }
        let start = i;
        while i < buf.len() && is_printable(buf[i]) {
            i += 1;
        }
        let len = i - start;
        if len >= MIN_CHARS {
            let slice = &buf[start..i];
            push_check(
                out,
                limits,
                StringRecord {
                    image_id,
                    rva: Rva(sec.rva.as_u64() + start as u64),
                    len: len as u64,
                    encoding: "ascii".into(),
                    text: String::from_utf8_lossy(slice).into_owned(),
                    entropy: entropy(slice),
                },
            )?;
        }
    }
    Ok(())
}

fn extract_utf16le(
    buf: &[u8],
    sec: &SectionRecord,
    image_id: ImageId,
    limits: &Limits,
    out: &mut Vec<StringRecord>,
) -> Result<(), RavelError> {
    if let Some(cap) = scan_cap(limits, out) {
        if let Ok((runs, _truncated)) =
            native_probe::probe_utf16le_strings(buf, MIN_CHARS as u64, cap)
        {
            if runs.len() >= cap {
                return Err(limit_error(limits));
            }
            for (offset, units) in runs {
                let start = offset as usize;
                let byte_len = (units as usize) * 2;
                let slice = &buf[start..start + byte_len];
                let text: String = slice.iter().step_by(2).map(|b| *b as char).collect();
                push_check(
                    out,
                    limits,
                    StringRecord {
                        image_id,
                        rva: Rva(sec.rva.as_u64() + offset),
                        len: units * 2,
                        encoding: "utf-16le".into(),
                        text,
                        entropy: entropy(slice),
                    },
                )?;
            }
            return Ok(());
        }
    }
    let mut i = 0usize;
    while i + 1 < buf.len() {
        if !is_printable(buf[i]) || buf[i + 1] != 0 {
            i += 1;
            continue;
        }
        let start = i;
        let mut text = String::new();
        while i + 1 < buf.len() && is_printable(buf[i]) && buf[i + 1] == 0 {
            text.push(buf[i] as char);
            i += 2;
        }
        if text.len() >= MIN_CHARS {
            let slice = &buf[start..i];
            push_check(
                out,
                limits,
                StringRecord {
                    image_id,
                    rva: Rva(sec.rva.as_u64() + start as u64),
                    len: (i - start) as u64,
                    encoding: "utf-16le".into(),
                    text,
                    entropy: entropy(slice),
                },
            )?;
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use shared_types::ImageId;

    fn section(file_size: u64) -> SectionRecord {
        SectionRecord {
            image_id: ImageId::new(),
            name: ".rodata".into(),
            rva: Rva(0x2000),
            vsize: file_size,
            file_off: 0,
            file_size,
            perms: 1,
            kind: "rodata".into(),
        }
    }

    #[test]
    fn extracts_ascii_utf16_with_entropy() {
        let mut buf = b"\x00\x01hello world\x00\x00".to_vec();
        // UTF-16LE "token" (double-NUL separator avoids an odd-alignment
        // run swallowing the last ASCII char — a real scanner behaviour).
        for b in b"token" {
            buf.extend_from_slice(&[*b, 0]);
        }
        buf.extend_from_slice(&[0, 0]);
        let image_id = ImageId::new();
        let out = extract_strings(&buf, &[section(buf.len() as u64)], image_id, &Limits::default())
            .expect("extract");
        assert!(out.iter().any(|s| s.text == "hello world"), "{out:?}");
        assert!(out.iter().any(|s| s.encoding == "utf-16le" && s.text == "token"), "{out:?}");
        for s in &out {
            assert!(s.validate().is_ok());
            assert_eq!(s.image_id, image_id);
        }
    }

    #[test]
    fn string_cap_is_limit_error() {
        let buf = b"aaaa\0bbbb\0cccc\0dddd\0".repeat(2);
        let mut limits = Limits::default();
        limits.max_strings = 3;
        let err = extract_strings(&buf, &[section(buf.len() as u64)], ImageId::new(), &limits)
            .expect_err("cap");
        assert_eq!(err.wire_code().as_str(), "LIMIT_EXCEEDED");
    }
}

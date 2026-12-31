// SPIKE ARTIFACT ONLY (engine round 3, ADR-0019 follow-up).
//
// WGSL compute design for parallel exact byte-pattern search: one
// invocation per candidate offset, early-exit needle comparison, and an
// atomic counter that caps recorded matches. This mirrors the semantics
// of the production CPU kernel `ravel_probe_find_substring_all`
// (AVX2-dispatched in ravel_probe.cpp), which remains the path actually
// executed today. Like entropy_histogram.wgsl, this shader is reviewed
// as real source and exposed through the Rust capability API, but no GPU
// execution is claimed from this build.

struct Params {
    haystack_len: u32,
    needle_len: u32,
    max_results: u32,
    _pad: u32,
}

@group(0) @binding(0) var<storage, read> haystack: array<u8>;
@group(0) @binding(1) var<storage, read> needle: array<u8>;
@group(0) @binding(2) var<storage, read_write> matches: array<u32>;
@group(0) @binding(3) var<storage, read_write> match_count: atomic<u32>;
@group(0) @binding(4) var<uniform> params: Params;

@compute @workgroup_size(64)
fn pattern_scan(@builtin(global_invocation_id) gid: vec3<u32>) {
    let offset = gid.x;
    if params.needle_len == 0u || offset + params.needle_len > params.haystack_len {
        return;
    }
    var matched = true;
    for (var i = 0u; i < params.needle_len; i = i + 1u) {
        if haystack[offset + i] != needle[i] {
            matched = false;
            break;
        }
    }
    if matched {
        let slot = atomicAdd(&match_count, 1u);
        if slot < params.max_results {
            matches[slot] = offset;
        }
    }
}

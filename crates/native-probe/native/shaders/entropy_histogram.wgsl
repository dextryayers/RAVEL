// SPIKE ARTIFACT ONLY (PLAN-C-CPP NCC-15.03, ADR-0019).
//
// This WGSL compute shader is the design spike for GPU entropy histograms:
// one workgroup per window, atomic byte histogram into a shared array,
// then a second pass could reduce counts to entropy on the host.
//
// It is intentionally NOT wired into any build target today: wgpu's MSRV
// (1.87) exceeds the workspace MSRV (1.85), so no GPU execution claim is
// made from this file. It exists so the shader language surface is
// reviewed as real source, not embedded strings, ahead of adoption.

struct Params {
    window_start: u32,
    window_len: u32,
    _pad0: u32,
    _pad1: u32,
}

@group(0) @binding(0) var<storage, read> bytes: array<u8>;
@group(0) @binding(1) var<storage, read_write> histogram: array<atomic<u32>, 256>;
@group(0) @binding(2) var<uniform> params: Params;

@compute @workgroup_size(64)
fn histogram_window(@builtin(global_invocation_id) gid: vec3<u32>) {
    let index = params.window_start + gid.x;
    if gid.x < params.window_len {
        let value = bytes[index];
        atomicAdd(&histogram[value], 1u);
    }
}

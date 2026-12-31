#pragma once

/* RAVEL native probe C ABI v1 (ADR-0013 seam; contract per PLAN-C-CPP.md
 * NCC-01):
 *  - Stateless functions (sum/fnv1a32/entropy/crc32/find_substring) are
 *    pure: safe to call concurrently from any thread, no globals, no
 *    allocation. Results are deterministic across calls and platforms.
 *  - Context functions (create/destroy/context_*) own one ProbeCtx:
 *    a context must be used by one thread at a time and destroyed
 *    exactly once; failed calls (-1..-4) do not mutate the context.
 *  - ravel_probe_find_substring additionally returns 1 = needle absent
 *    (not an error); every other function returns 0 on success.
 *  - Callers must check abi_version() via the Rust wrapper's verify_abi()
 *    gate before relying on this surface.
 *
 * Plain C linkage only: no STL types, no exceptions, no ownership across
 * the boundary. Buffers are described by (pointer, length) pairs; output
 * goes through caller-provided pointers. Negative returns are contract
 * errors shared with the Rust wrapper (-1 null out, -2 null input,
 * -3 overflow, -4 null context); find_substring additionally returns
 * 1 for "needle absent". */

#include <stdint.h>

#ifdef __cplusplus
extern "C" {
#endif

uint32_t ravel_probe_abi_version(void);

int32_t ravel_probe_sum_i64(const int64_t* data, uint64_t len, int64_t* out);
int32_t ravel_probe_fnv1a32(const uint8_t* data, uint64_t len, uint32_t* out);
int32_t ravel_probe_entropy_milli(const uint8_t* data, uint64_t len, uint32_t* out);
/* Implemented in ravel_crc32.c (pure C TU). */
int32_t ravel_probe_crc32(const uint8_t* data, uint64_t len, uint32_t* out);
/* Implemented in ravel_checksums.c (pure C TU, stateless). */
int32_t ravel_probe_adler32(const uint8_t* data, uint64_t len, uint32_t* out);
int32_t ravel_probe_fnv1a64(const uint8_t* data, uint64_t len, uint64_t* out);
int32_t ravel_probe_byte_histogram(const uint8_t* data, uint64_t len,
                                   uint64_t* out_counts /* 256 entries */);
/* Implemented in ravel_strings.c (pure C TU, stateless).
 * out_pairs receives interleaved (offset, length) u64 pairs, at most
 * out_cap of them; *out_truncated is 1 when more runs existed.
 * Returns -5 for invalid arguments (min_len == 0 or out_cap == 0). */
int32_t ravel_probe_ascii_strings(const uint8_t* data, uint64_t len, uint64_t min_len,
                                  uint64_t* out_pairs, uint64_t out_cap,
                                  uint64_t* out_written, int32_t* out_truncated);
int32_t ravel_probe_utf16le_strings(const uint8_t* data, uint64_t len, uint64_t min_len,
                                    uint64_t* out_pairs, uint64_t out_cap,
                                    uint64_t* out_written, int32_t* out_truncated);
int32_t ravel_probe_find_substring(const uint8_t* haystack, uint64_t hay_len,
                                   const uint8_t* needle, uint64_t needle_len,
                                   uint64_t* out);

/* All-occurrences BMH search and multi-pattern Aho-Corasick scan
 * (stateless; results capped by out_cap with *out_truncated set when more
 * matches existed than fit). AC pattern constraints, revalidated in C++:
 * 1..256 patterns, each non-empty, total pattern bytes <= 8192. */
int32_t ravel_probe_find_substring_all(const uint8_t* haystack, uint64_t hay_len,
                                       const uint8_t* needle, uint64_t needle_len,
                                       uint64_t* out_offsets, uint64_t out_cap,
                                       uint64_t* out_written, int32_t* out_truncated);
int32_t ravel_probe_aho_corasick(const uint8_t* haystack, uint64_t hay_len,
                                 const uint8_t* patterns_concat, uint64_t patterns_len,
                                 const uint64_t* pattern_offsets,
                                 const uint64_t* pattern_lens, uint64_t pattern_count,
                                 uint64_t* out_offsets, uint64_t* out_pattern_idx,
                                 uint64_t out_cap, uint64_t* out_written,
                                 int32_t* out_truncated);

/* Windowed entropy (stateless): full windows only, starts at 0, stride,
 * 2*stride, ... while start + window <= len. Class bands: <5500 milli =
 * low, <7200 = medium, >=7200 = high (mirrors the intelligence engine). */
int32_t ravel_probe_entropy_windows(const uint8_t* data, uint64_t len, uint64_t window,
                                    uint64_t stride, uint32_t* out_milli, uint64_t out_cap,
                                    uint64_t* out_written, int32_t* out_truncated);
uint32_t ravel_probe_entropy_class(uint32_t milli);
/* Structural fingerprint (stateless): FNV-1a64 over domain-tagged token
 * sequence (order-sensitive), edge list and string list as provided —
 * canonical ordering (sorted/deduped) is the caller's contract, verified
 * against their reference implementation in tests. Lengths must sum
 * exactly to the concat lengths or the call returns -5. */
int32_t ravel_probe_structural_fingerprint(const uint8_t* tokens_concat, uint64_t tokens_len,
                                           const uint64_t* token_lens, uint64_t token_count,
                                           const uint32_t* edges, uint64_t edge_count,
                                           const uint8_t* strings_concat, uint64_t strings_len,
                                           const uint64_t* string_lens, uint64_t string_count,
                                           uint64_t* out);

/* Constant folding (stateless): kinds 0=Add 1=Sub 2=Mul 3=And 4=Or 5=Xor
 * 6=Shl 7=Shr(logical) 8=other (passthrough). Widths must be 1..=64.
 * Shifts >= 128 mirror the Rust decompiler: Shl passes through unfolded,
 * Shr folds to 0. Implemented in ravel_probe.cpp. */
int32_t ravel_probe_fold_constants(const uint32_t* kinds, const uint64_t* values_a,
                                   const uint64_t* values_b, const uint32_t* widths,
                                   uint64_t count, uint64_t* out_values,
                                   uint32_t* out_folded);
/* Graph engine (stateless, implemented in ravel_graph.cpp): CSR build
 * (sorted, deduped), iterative bitset dominators (unreachable = empty
 * set; node_count <= 8192), BFS levels (0xFFFFFFFF = unreachable),
 * strongly connected components (iterative Kosaraju; deterministic ids
 * in reverse finish order), and natural loops from an immediate-
 * dominator array (idom[root] == root, idom[node] == -1 unreachable;
 * node_count <= 8192). Natural-loop output is flat (header, node) u64
 * pairs sorted by header then node, merged per header; call with
 * out_cap == 0 and out_pairs == NULL to count *out_total first. */
int32_t ravel_probe_csr_build(const uint32_t* edges, uint64_t edge_count, uint32_t node_count,
                              uint64_t* out_row_ptr, uint32_t* out_cols, uint64_t out_col_cap,
                              uint64_t* out_col_count);
int32_t ravel_probe_dominators(const uint32_t* edges, uint64_t edge_count, uint32_t node_count,
                               uint32_t entry, uint64_t* out_bits, uint64_t words_per_node);
int32_t ravel_probe_bfs_levels(const uint32_t* edges, uint64_t edge_count, uint32_t node_count,
                               uint32_t entry, uint32_t* out_levels);
int32_t ravel_probe_scc(const uint32_t* edges, uint64_t edge_count, uint32_t node_count,
                        uint32_t* out_component, uint32_t* out_count);
int32_t ravel_probe_natural_loops(const uint32_t* edges, uint64_t edge_count, uint32_t node_count,
                                  const int32_t* idom, uint64_t* out_pairs, uint64_t out_cap,
                                  uint64_t* out_total, int32_t* out_truncated);

/* Linux debug helper (implemented in ravel_debug_linux.cpp; Linux only).
 * Returns -6 on backend/ptrace failure. The caller must hold an approved
 * consent record (debugger-core SessionController) before attach; these
 * primitives enforce no policy themselves. Register order on x86_64:
 * r15 r14 r13 r12 rbp rbx r11 r10 r9 r8 rax rcx rdx rsi rdi rip. */
int32_t ravel_debug_attach(int32_t pid);
int32_t ravel_debug_read_regs(int32_t pid, uint64_t* out_values, uint32_t out_cap,
                              uint32_t* out_count);
int32_t ravel_debug_detach(int32_t pid, int32_t resume);

/* Runtime CPU feature probe for the SIMD dispatch path (1 = AVX2 usable
 * on this host/compiler combination, 0 otherwise). Stateless. */
uint32_t ravel_probe_has_avx2(void);

typedef struct ProbeCtx ProbeCtx;

ProbeCtx* ravel_probe_create(void);
void ravel_probe_destroy(ProbeCtx* ctx);
int32_t ravel_probe_context_sum(ProbeCtx* ctx, const int64_t* data, uint64_t len,
                                int64_t* out);
int32_t ravel_probe_context_fnv1a32(ProbeCtx* ctx, const uint8_t* data, uint64_t len,
                                    uint32_t* out);
uint64_t ravel_probe_context_calls(const ProbeCtx* ctx);

#ifdef __cplusplus
}
#endif

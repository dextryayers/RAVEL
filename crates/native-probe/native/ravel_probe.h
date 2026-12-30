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

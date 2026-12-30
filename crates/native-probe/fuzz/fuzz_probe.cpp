// Nightly libFuzzer harness for the native probe kernels (PLAN-1
// PHASE-18.02.001, PLAN-C-CPP NCC-13.02). This file is NOT part of the
// shipped build (build.rs compiles only ../native/* TUs); it exists so
// the campaign in .github/workflows/native-fuzz-nightly.yml can compile
// the real kernel sources with clang -fsanitize=fuzzer,address,undefined
// and drive every stateless kernel plus one context lifecycle per input.
//
// Invariant violations abort (libFuzzer reports them as crashes); kernel
// contract errors (-1..-5) on deliberately odd derived parameters are
// tolerated, sanitizer findings are not.

#include "ravel_probe.h"

#include <cstdint>
#include <cstdlib>
#include <cstring>

namespace {

void Require(bool condition) {
    if (!condition) {
        std::abort();
    }
}

uint8_t ByteAt(const uint8_t* data, uint64_t len, uint64_t index) {
    return len == 0 ? 0 : data[index % len];
}

}  // namespace

extern "C" int LLVMFuzzerTestOneInput(const uint8_t* data, size_t size) {
    // Cap the working set: campaign inputs beyond 8 KiB exercise the same
    // kernel paths while keeping each iteration fast under ASan.
    const uint64_t len = size > 8192 ? 8192 : size;
    if (len == 0) {
        return 0;
    }

    uint32_t crc = 0;
    uint32_t adler = 0;
    uint64_t fnv = 0;
    uint32_t entropy = 0;
    Require(ravel_probe_crc32(data, len, &crc) == 0);
    Require(ravel_probe_adler32(data, len, &adler) == 0);
    Require(ravel_probe_fnv1a64(data, len, &fnv) == 0);
    Require(ravel_probe_entropy_milli(data, len, &entropy) == 0);
    Require(entropy <= 8000);

    uint64_t histogram[256] = {};
    Require(ravel_probe_byte_histogram(data, len, histogram) == 0);
    uint64_t total = 0;
    for (uint64_t count : histogram) {
        total += count;
    }
    Require(total == len);

    uint64_t offsets[64] = {};
    uint64_t written = 0;
    int32_t truncated = 0;
    const uint8_t needle[5] = {'r', 'a', 'v', 'e', 'l'};
    Require(ravel_probe_find_substring_all(data, len, needle, sizeof(needle), offsets, 64,
                                           &written, &truncated) == 0);
    Require(written <= 64);
    for (uint64_t i = 0; i < written; ++i) {
        Require(offsets[i] + sizeof(needle) <= len);
        Require(std::memcmp(data + offsets[i], needle, sizeof(needle)) == 0);
        if (i > 0) {
            Require(offsets[i] > offsets[i - 1]);
        }
    }

    const uint8_t patterns[] = {'r', 'a', 'v', 'e', 'l', 0x00, 0x01};
    const uint64_t pattern_lens[2] = {5, 2};
    const uint64_t pattern_offsets[2] = {0, 5};
    uint64_t ac_offsets[64] = {};
    uint64_t ac_pattern_idx[64] = {};
    Require(ravel_probe_aho_corasick(data, len, patterns, sizeof(patterns), pattern_offsets,
                                     pattern_lens, 2, ac_offsets, ac_pattern_idx, 64, &written,
                                     &truncated) == 0);
    Require(written <= 64);
    for (uint64_t i = 0; i < written; ++i) {
        Require(ac_pattern_idx[i] < 2);
        const uint64_t plen = pattern_lens[ac_pattern_idx[i]];
        Require(ac_offsets[i] + plen <= len);
        Require(std::memcmp(data + ac_offsets[i], patterns + pattern_offsets[ac_pattern_idx[i]],
                            static_cast<size_t>(plen)) == 0);
    }

    uint64_t pairs[128] = {};
    Require(ravel_probe_ascii_strings(data, len, 4, pairs, 64, &written, &truncated) == 0);
    Require(written <= 64);
    for (uint64_t i = 0; i < written; ++i) {
        const uint64_t offset = pairs[2 * i];
        const uint64_t run = pairs[2 * i + 1];
        Require(run >= 4);
        Require(offset + run <= len);
        for (uint64_t j = 0; j < run; ++j) {
            const uint8_t byte = data[offset + j];
            Require(byte >= 0x20 && byte < 0x7F);
        }
    }
    Require(ravel_probe_utf16le_strings(data, len, 4, pairs, 64, &written, &truncated) == 0);

    uint32_t windows[64] = {};
    const uint64_t window = 1 + (ByteAt(data, len, 7) % 64);
    const uint64_t stride = 1 + (ByteAt(data, len, 11) % 64);
    Require(ravel_probe_entropy_windows(data, len, window, stride, windows, 64, &written,
                                        &truncated) == 0);
    for (uint64_t i = 0; i < written; ++i) {
        Require(windows[i] <= 8000);
    }

    // Graph kernels on a small derived edge set (node_count <= 32).
    const uint32_t node_count = 1 + (ByteAt(data, len, 3) % 32);
    const uint64_t entry = ByteAt(data, len, 5) % node_count;
    const uint64_t edge_count = ByteAt(data, len, 13) % 32;
    uint32_t edges[64] = {};
    for (uint64_t i = 0; i < edge_count; ++i) {
        edges[2 * i] = ByteAt(data, len, 17 + 2 * i) % node_count;
        edges[2 * i + 1] = ByteAt(data, len, 18 + 2 * i) % node_count;
    }
    uint64_t row_ptr[64] = {};
    uint32_t cols[64] = {};
    uint64_t col_count = 0;
    Require(ravel_probe_csr_build(edges, edge_count, node_count, row_ptr, cols, 64,
                                  &col_count) == 0);
    Require(col_count <= edge_count);
    // Contract: kernel writes node_count * words_per_node u64 values
    // (max 32 * 1 here). A 20s campaign run caught this buffer under-sized.
    uint64_t bits[32 * 1] = {};
    const uint64_t words_per_node = (node_count + 63) / 64;
    Require(ravel_probe_dominators(edges, edge_count, node_count, entry, bits,
                                   words_per_node) == 0);
    uint32_t levels[32] = {};
    Require(ravel_probe_bfs_levels(edges, edge_count, node_count, entry, levels) == 0);
    Require(levels[entry] == 0);

    // Constant folding on a derived columnar batch (widths forced 1..=64).
    const uint64_t fold_count = ByteAt(data, len, 23) % 9;
    uint32_t kinds[16] = {};
    uint64_t values_a[16] = {};
    uint64_t values_b[16] = {};
    uint32_t widths[16] = {};
    uint64_t folded_values[16] = {};
    uint32_t folded_flags[16] = {};
    for (uint64_t i = 0; i < fold_count; ++i) {
        kinds[i] = ByteAt(data, len, 31 + i) % 9;
        values_a[i] = ByteAt(data, len, 41 + i);
        values_b[i] = ByteAt(data, len, 53 + i);
        widths[i] = 1 + (ByteAt(data, len, 61 + i) % 64);
    }
    Require(ravel_probe_fold_constants(kinds, values_a, values_b, widths, fold_count,
                                       folded_values, folded_flags) == 0);

    // One context lifecycle per input: create, two calls, destroy once.
    ProbeCtx* ctx = ravel_probe_create();
    Require(ctx != nullptr);
    int64_t sum = 0;
    const int64_t sample[1] = {static_cast<int64_t>(ByteAt(data, len, 1))};
    Require(ravel_probe_context_sum(ctx, sample, 1, &sum) == 0);
    Require(sum == sample[0]);
    uint32_t ctx_fnv = 0;
    Require(ravel_probe_context_fnv1a32(ctx, data, len, &ctx_fnv) == 0);
    Require(ravel_probe_context_calls(ctx) == 2);
    ravel_probe_destroy(ctx);

    (void)crc;
    (void)adler;
    (void)fnv;
    return 0;
}

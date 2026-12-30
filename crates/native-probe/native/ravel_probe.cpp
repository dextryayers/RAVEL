#include "ravel_probe.h"

#include <array>
#include <cmath>
#include <cstddef>
#include <cstdint>
#include <cstring>
#include <new>
#include <vector>
#if defined(__x86_64__) && (defined(__GNUC__) || defined(__clang__))
#include <immintrin.h>
#define RAVEL_HAVE_AVX2_RUNTIME 1
#endif

extern "C" {

uint32_t ravel_probe_abi_version() {
    return 1u;
}

int32_t ravel_probe_sum_i64(const int64_t* data, uint64_t len, int64_t* out) {
    if (out == nullptr) {
        return -1;
    }
    if (len > 0 && data == nullptr) {
        return -2;
    }
    __int128 acc = 0;
    for (uint64_t i = 0; i < len; ++i) {
        acc += static_cast<__int128>(data[i]);
    }
    if (acc > INT64_MAX || acc < INT64_MIN) {
        return -3;
    }
    *out = static_cast<int64_t>(acc);
    return 0;
}

int32_t ravel_probe_fnv1a32(const uint8_t* data, uint64_t len, uint32_t* out) {
    if (out == nullptr) {
        return -1;
    }
    if (len > 0 && data == nullptr) {
        return -2;
    }
    uint32_t h = 2166136261u;
    for (uint64_t i = 0; i < len; ++i) {
        h ^= static_cast<uint32_t>(data[i]);
        h *= 16777619u;
    }
    *out = h;
    return 0;
}

struct ProbeCtx {
    uint64_t calls = 0;
};

ProbeCtx* ravel_probe_create() {
    return new (std::nothrow) ProbeCtx();
}

void ravel_probe_destroy(ProbeCtx* ctx) {
    delete ctx;
}

int32_t ravel_probe_context_sum(ProbeCtx* ctx, const int64_t* data, uint64_t len, int64_t* out) {
    if (ctx == nullptr) {
        return -4;
    }
    if (out == nullptr) {
        return -1;
    }
    if (len > 0 && data == nullptr) {
        return -2;
    }
    __int128 acc = 0;
    for (uint64_t i = 0; i < len; ++i) {
        acc += static_cast<__int128>(data[i]);
    }
    if (acc > INT64_MAX || acc < INT64_MIN) {
        return -3;
    }
    ctx->calls += 1;
    *out = static_cast<int64_t>(acc);
    return 0;
}

int32_t ravel_probe_context_fnv1a32(ProbeCtx* ctx, const uint8_t* data, uint64_t len, uint32_t* out) {
    if (ctx == nullptr) {
        return -4;
    }
    if (out == nullptr) {
        return -1;
    }
    if (len > 0 && data == nullptr) {
        return -2;
    }
    uint32_t h = 2166136261u;
    for (uint64_t i = 0; i < len; ++i) {
        h ^= static_cast<uint32_t>(data[i]);
        h *= 16777619u;
    }
    ctx->calls += 1;
    *out = h;
    return 0;
}

uint64_t ravel_probe_context_calls(const ProbeCtx* ctx) {
    return ctx == nullptr ? 0 : ctx->calls;
}

int32_t ravel_probe_entropy_milli(const uint8_t* data, uint64_t len, uint32_t* out) {
    if (out == nullptr) {
        return -1;
    }
    if (len > 0 && data == nullptr) {
        return -2;
    }
    if (len == 0) {
        *out = 0;
        return 0;
    }
    uint64_t counts[256] = {};
    for (uint64_t i = 0; i < len; ++i) {
        counts[data[i]] += 1;
    }
    double entropy = 0.0;
    for (int b = 0; b < 256; ++b) {
        if (counts[b] == 0) {
            continue;
        }
        const double p = static_cast<double>(counts[b]) / static_cast<double>(len);
        entropy -= p * (std::log(p) / std::log(2.0));
    }
    long rounded = std::lround(entropy * 1000.0);
    if (rounded < 0) {
        rounded = 0;
    }
    if (rounded > 8000) {
        rounded = 8000;
    }
    *out = static_cast<uint32_t>(rounded);
    return 0;
}

uint32_t ravel_probe_has_avx2() {
#if defined(RAVEL_HAVE_AVX2_RUNTIME)
    __builtin_cpu_init();
    return __builtin_cpu_supports("avx2") ? 1u : 0u;
#else
    return 0u;
#endif
}

#if defined(RAVEL_HAVE_AVX2_RUNTIME)
__attribute__((target("avx2"))) static int64_t ravel_find_avx2(const uint8_t* haystack,
                                                               uint64_t hay_len,
                                                               const uint8_t* needle,
                                                               uint64_t needle_len) {
    const uint64_t limit = hay_len - needle_len;
    const __m256i first = _mm256_set1_epi8(static_cast<char>(needle[0]));
    const __m256i last = _mm256_set1_epi8(static_cast<char>(needle[needle_len - 1]));
    uint64_t i = 0;
    while (i + 32 + needle_len - 1 <= hay_len) {
        const __m256i block_first = _mm256_loadu_si256(reinterpret_cast<const __m256i*>(haystack + i));
        const __m256i block_last =
            _mm256_loadu_si256(reinterpret_cast<const __m256i*>(haystack + i + needle_len - 1));
        uint32_t mask = static_cast<uint32_t>(_mm256_movemask_epi8(_mm256_cmpeq_epi8(block_first, first))) &
                        static_cast<uint32_t>(_mm256_movemask_epi8(_mm256_cmpeq_epi8(block_last, last)));
        while (mask != 0) {
            const uint64_t bit = static_cast<uint64_t>(__builtin_ctz(mask));
            const uint64_t pos = i + bit;
            if (pos <= limit && std::memcmp(haystack + pos, needle, static_cast<size_t>(needle_len)) == 0) {
                return static_cast<int64_t>(pos);
            }
            mask &= mask - 1;
        }
        i += 32;
    }
    for (; i <= limit; ++i) {
        if (std::memcmp(haystack + i, needle, static_cast<size_t>(needle_len)) == 0) {
            return static_cast<int64_t>(i);
        }
    }
    return -1;
}
#endif

// Boyer-Moore-Horspool substring search. Returns 0 with *out = first match
// index, 1 when the needle is absent, or a negative contract error.
// On x86-64 GCC/Clang builds with runtime AVX2 support, an AVX2 candidate
// scan answers first (identical semantics); otherwise scalar BMH runs.
int32_t ravel_probe_find_substring(const uint8_t* haystack, uint64_t hay_len,
                                   const uint8_t* needle, uint64_t needle_len,
                                   uint64_t* out) {
    if (out == nullptr) {
        return -1;
    }
    if ((hay_len > 0 && haystack == nullptr) || (needle_len > 0 && needle == nullptr)) {
        return -2;
    }
    if (needle_len == 0) {
        *out = 0;
        return 0;
    }
    if (needle_len > hay_len) {
        return 1;
    }
#if defined(RAVEL_HAVE_AVX2_RUNTIME)
    if (ravel_probe_has_avx2() != 0) {
        const int64_t found = ravel_find_avx2(haystack, hay_len, needle, needle_len);
        if (found >= 0) {
            *out = static_cast<uint64_t>(found);
            return 0;
        }
        return 1;
    }
#endif
    uint64_t shift[256];
    for (int b = 0; b < 256; ++b) {
        shift[b] = needle_len;
    }
    for (uint64_t i = 0; i + 1 < needle_len; ++i) {
        shift[needle[i]] = needle_len - 1 - i;
    }
    uint64_t i = 0;
    const uint64_t last_start = hay_len - needle_len;
    while (i <= last_start) {
        int64_t j = static_cast<int64_t>(needle_len) - 1;
        while (j >= 0 && needle[static_cast<size_t>(j)] == haystack[i + static_cast<size_t>(j)]) {
            --j;
        }
        if (j < 0) {
            *out = i;
            return 0;
        }
        i += shift[haystack[i + needle_len - 1]];
    }
    return 1;
}

int32_t ravel_probe_find_substring_all(const uint8_t* haystack, uint64_t hay_len,
                                       const uint8_t* needle, uint64_t needle_len,
                                       uint64_t* out_offsets, uint64_t out_cap,
                                       uint64_t* out_written, int32_t* out_truncated) {
    if (out_offsets == nullptr || out_written == nullptr || out_truncated == nullptr) {
        return -1;
    }
    if ((hay_len > 0 && haystack == nullptr) || (needle_len > 0 && needle == nullptr)) {
        return -2;
    }
    if (needle_len == 0 || out_cap == 0) {
        return -5;
    }
    *out_written = 0;
    *out_truncated = 0;
    if (needle_len > hay_len) {
        return 0;
    }
    uint64_t shift[256];
    for (int b = 0; b < 256; ++b) {
        shift[b] = needle_len;
    }
    for (uint64_t i = 0; i + 1 < needle_len; ++i) {
        shift[needle[i]] = needle_len - 1 - i;
    }
    uint64_t written = 0;
    int32_t truncated = 0;
    uint64_t i = 0;
    const uint64_t last_start = hay_len - needle_len;
    while (i <= last_start) {
        int64_t j = static_cast<int64_t>(needle_len) - 1;
        while (j >= 0 && needle[static_cast<size_t>(j)] == haystack[i + static_cast<size_t>(j)]) {
            --j;
        }
        if (j < 0) {
            if (written < out_cap) {
                out_offsets[written] = i;
                written += 1;
            } else {
                truncated = 1;
                break;
            }
        }
        i += shift[haystack[i + needle_len - 1]];
    }
    *out_written = written;
    *out_truncated = truncated;
    return 0;
}

namespace {

struct AcNode {
    std::array<int32_t, 256> next;
    int32_t fail = 0;
    int32_t out_link = -1;
    int32_t pattern = -1;
    AcNode() { next.fill(-1); }
};

}  // namespace

int32_t ravel_probe_aho_corasick(const uint8_t* haystack, uint64_t hay_len,
                                 const uint8_t* patterns_concat, uint64_t patterns_len,
                                 const uint64_t* pattern_offsets,
                                 const uint64_t* pattern_lens, uint64_t pattern_count,
                                 uint64_t* out_offsets, uint64_t* out_pattern_idx,
                                 uint64_t out_cap, uint64_t* out_written,
                                 int32_t* out_truncated) {
    if (out_offsets == nullptr || out_pattern_idx == nullptr || out_written == nullptr ||
        out_truncated == nullptr) {
        return -1;
    }
    if ((hay_len > 0 && haystack == nullptr) ||
        (patterns_len > 0 && patterns_concat == nullptr) ||
        pattern_offsets == nullptr || pattern_lens == nullptr) {
        return -2;
    }
    if (pattern_count == 0 || pattern_count > 256 || out_cap == 0) {
        return -5;
    }
    uint64_t total_pattern_bytes = 0;
    for (uint64_t p = 0; p < pattern_count; ++p) {
        if (pattern_lens[p] == 0 ||
            pattern_offsets[p] > patterns_len || pattern_lens[p] > patterns_len - pattern_offsets[p]) {
            return -5;
        }
        total_pattern_bytes += pattern_lens[p];
    }
    if (total_pattern_bytes > 8192) {
        return -5;
    }
    *out_written = 0;
    *out_truncated = 0;

    std::vector<AcNode> nodes;
    nodes.reserve(static_cast<size_t>(total_pattern_bytes) + 1);
    nodes.emplace_back();
    for (uint64_t p = 0; p < pattern_count; ++p) {
        int32_t node = 0;
        for (uint64_t k = 0; k < pattern_lens[p]; ++k) {
            const uint8_t byte = patterns_concat[pattern_offsets[p] + k];
            if (nodes[static_cast<size_t>(node)].next[byte] < 0) {
                nodes[static_cast<size_t>(node)].next[byte] = static_cast<int32_t>(nodes.size());
                nodes.emplace_back();
            }
            node = nodes[static_cast<size_t>(node)].next[byte];
        }
        nodes[static_cast<size_t>(node)].pattern = static_cast<int32_t>(p);
    }
    // Build failure links with a completed goto table (BFS).
    std::vector<int32_t> queue;
    queue.reserve(nodes.size());
    for (int b = 0; b < 256; ++b) {
        int32_t child = nodes[0].next[static_cast<size_t>(b)];
        if (child >= 0) {
            nodes[static_cast<size_t>(child)].fail = 0;
            queue.push_back(child);
        } else {
            nodes[0].next[static_cast<size_t>(b)] = 0;
        }
    }
    for (size_t head = 0; head < queue.size(); ++head) {
        const int32_t v = queue[head];
        const int32_t link = nodes[static_cast<size_t>(v)].fail;
        nodes[static_cast<size_t>(v)].out_link =
            nodes[static_cast<size_t>(link)].pattern >= 0 ? link : nodes[static_cast<size_t>(link)].out_link;
        for (int b = 0; b < 256; ++b) {
            int32_t child = nodes[static_cast<size_t>(v)].next[static_cast<size_t>(b)];
            if (child >= 0) {
                nodes[static_cast<size_t>(child)].fail =
                    nodes[static_cast<size_t>(link)].next[static_cast<size_t>(b)];
                queue.push_back(child);
            } else {
                nodes[static_cast<size_t>(v)].next[static_cast<size_t>(b)] =
                    nodes[static_cast<size_t>(link)].next[static_cast<size_t>(b)];
            }
        }
    }

    uint64_t written = 0;
    int32_t truncated = 0;
    int32_t state = 0;
    for (uint64_t i = 0; i < hay_len; ++i) {
        state = nodes[static_cast<size_t>(state)].next[haystack[i]];
        for (int32_t node = state; node >= 0; node = nodes[static_cast<size_t>(node)].out_link) {
            const int32_t pattern = nodes[static_cast<size_t>(node)].pattern;
            if (pattern < 0) {
                continue;
            }
            if (written < out_cap) {
                out_offsets[written] = i + 1 - pattern_lens[static_cast<size_t>(pattern)];
                out_pattern_idx[written] = static_cast<uint64_t>(pattern);
                written += 1;
            } else {
                truncated = 1;
            }
            if (truncated != 0) {
                break;
            }
        }
        if (truncated != 0) {
            break;
        }
    }
    *out_written = written;
    *out_truncated = truncated;
    return 0;
}

int32_t ravel_probe_entropy_windows(const uint8_t* data, uint64_t len, uint64_t window,
                                    uint64_t stride, uint32_t* out_milli, uint64_t out_cap,
                                    uint64_t* out_written, int32_t* out_truncated) {
    if (out_milli == nullptr || out_written == nullptr || out_truncated == nullptr) {
        return -1;
    }
    if (len > 0 && data == nullptr) {
        return -2;
    }
    if (window == 0 || stride == 0 || out_cap == 0) {
        return -5;
    }
    *out_written = 0;
    *out_truncated = 0;
    if (len < window) {
        return 0;
    }
    uint64_t counts[256] = {};
    for (uint64_t i = 0; i < window; ++i) {
        counts[data[i]] += 1;
    }
    uint64_t written = 0;
    int32_t truncated = 0;
    for (uint64_t start = 0;; start += stride) {
        double entropy = 0.0;
        for (int b = 0; b < 256; ++b) {
            if (counts[b] == 0) {
                continue;
            }
            const double p = static_cast<double>(counts[b]) / static_cast<double>(window);
            entropy -= p * (std::log(p) / std::log(2.0));
        }
        long rounded = std::lround(entropy * 1000.0);
        if (rounded < 0) {
            rounded = 0;
        }
        if (rounded > 8000) {
            rounded = 8000;
        }
        if (written < out_cap) {
            out_milli[written] = static_cast<uint32_t>(rounded);
            written += 1;
        } else {
            truncated = 1;
            break;
        }
        const uint64_t next = start + stride;
        if (next + window > len) {
            break;
        }
        if (stride >= window) {
            for (int b = 0; b < 256; ++b) {
                counts[b] = 0;
            }
            for (uint64_t i = next; i < next + window; ++i) {
                counts[data[i]] += 1;
            }
        } else {
            for (uint64_t i = start; i < next; ++i) {
                counts[data[i]] -= 1;
            }
            for (uint64_t i = start + window; i < next + window; ++i) {
                counts[data[i]] += 1;
            }
        }
    }
    *out_written = written;
    *out_truncated = truncated;
    return 0;
}

uint32_t ravel_probe_entropy_class(uint32_t milli) {
    // Bands mirror the intelligence engine: >= 7.2 bits/byte is the
    // high-entropy packer signal threshold; below 5.5 is low.
    if (milli >= 7200) {
        return 2;
    }
    if (milli >= 5500) {
        return 1;
    }
    return 0;
}

namespace {

inline void fnv_mix_byte(uint64_t& hash, uint8_t byte) {
    hash ^= static_cast<uint64_t>(byte);
    hash *= 1099511628211ull;
}

inline void fnv_mix_u64(uint64_t& hash, uint64_t value) {
    for (int i = 0; i < 8; ++i) {
        fnv_mix_byte(hash, static_cast<uint8_t>((value >> (8 * i)) & 0xFFu));
    }
}

}  // namespace

int32_t ravel_probe_structural_fingerprint(const uint8_t* tokens_concat, uint64_t tokens_len,
                                           const uint64_t* token_lens, uint64_t token_count,
                                           const uint32_t* edges, uint64_t edge_count,
                                           const uint8_t* strings_concat, uint64_t strings_len,
                                           const uint64_t* string_lens, uint64_t string_count,
                                           uint64_t* out) {
    if (out == nullptr) {
        return -1;
    }
    if ((tokens_len > 0 && tokens_concat == nullptr) ||
        (strings_len > 0 && strings_concat == nullptr) ||
        (token_count > 0 && token_lens == nullptr) ||
        (edge_count > 0 && edges == nullptr) ||
        (string_count > 0 && string_lens == nullptr)) {
        return -2;
    }
    uint64_t token_bytes = 0;
    for (uint64_t i = 0; i < token_count; ++i) {
        token_bytes += token_lens[i];
        if (token_bytes > tokens_len) {
            return -5;
        }
    }
    if (token_bytes != tokens_len) {
        return -5;
    }
    uint64_t string_bytes = 0;
    for (uint64_t i = 0; i < string_count; ++i) {
        string_bytes += string_lens[i];
        if (string_bytes > strings_len) {
            return -5;
        }
    }
    if (string_bytes != strings_len) {
        return -5;
    }
    uint64_t hash = 14695981039346656037ull;
    fnv_mix_byte(hash, static_cast<uint8_t>('T'));
    uint64_t offset = 0;
    for (uint64_t i = 0; i < token_count; ++i) {
        fnv_mix_u64(hash, token_lens[i]);
        for (uint64_t k = 0; k < token_lens[i]; ++k) {
            fnv_mix_byte(hash, tokens_concat[offset + k]);
        }
        offset += token_lens[i];
    }
    fnv_mix_byte(hash, static_cast<uint8_t>('E'));
    fnv_mix_u64(hash, edge_count);
    for (uint64_t i = 0; i < edge_count; ++i) {
        fnv_mix_u64(hash, static_cast<uint64_t>(edges[i * 2]));
        fnv_mix_u64(hash, static_cast<uint64_t>(edges[i * 2 + 1]));
    }
    fnv_mix_byte(hash, static_cast<uint8_t>('S'));
    offset = 0;
    for (uint64_t i = 0; i < string_count; ++i) {
        fnv_mix_u64(hash, string_lens[i]);
        for (uint64_t k = 0; k < string_lens[i]; ++k) {
            fnv_mix_byte(hash, strings_concat[offset + k]);
        }
        offset += string_lens[i];
    }
    *out = hash;
    return 0;
}

int32_t ravel_probe_fold_constants(const uint32_t* kinds, const uint64_t* values_a,
                                   const uint64_t* values_b, const uint32_t* widths,
                                   uint64_t count, uint64_t* out_values, uint32_t* out_folded) {
    if (out_values == nullptr || out_folded == nullptr) {
        return -1;
    }
    if (count > 0 && (kinds == nullptr || values_a == nullptr || values_b == nullptr ||
                      widths == nullptr)) {
        return -2;
    }
    for (uint64_t i = 0; i < count; ++i) {
        const uint32_t width = widths[i];
        if (width == 0 || width > 64) {
            return -5;
        }
        const uint64_t mask = width == 64 ? ~0ull : ((1ull << width) - 1ull);
        const uint64_t left = values_a[i] & mask;
        const uint64_t right = values_b[i] & mask;
        uint64_t folded = 0;
        bool ok = true;
        switch (kinds[i]) {
            case 0: folded = (left + right) & mask; break;
            case 1: folded = (left - right) & mask; break;
            case 2: folded = (left * right) & mask; break;
            case 3: folded = left & right; break;
            case 4: folded = left | right; break;
            case 5: folded = left ^ right; break;
            case 6:
                if (right >= 128) { ok = false; } else {
                    folded = static_cast<uint64_t>((static_cast<unsigned __int128>(left) << right) & mask);
                }
                break;
            case 7:
                folded = right >= 128 ? 0 : (left >> right);
                break;
            default:
                ok = false;
                break;
        }
        out_values[i] = ok ? folded : values_a[i];
        out_folded[i] = ok ? 1u : 0u;
    }
    return 0;
}

}  // extern "C"

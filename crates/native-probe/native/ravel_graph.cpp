/* RAVEL graph engine kernels — C++ (PLAN-C-CPP NCC-07).
 *
 * CSR construction, iterative bitset dominators, and BFS layering over
 * directed graphs given as flat edge pairs. All kernels are stateless,
 * allocate only bounded internal workspace, and revalidate endpoint
 * ranges before touching output buffers. Dominator sets are returned as
 * flattened bitsets (node_count x words); unreachable nodes get empty
 * sets, mirroring the Rust control-flow analysis semantics. */

#include "ravel_probe.h"

#include <algorithm>
#include <cstddef>
#include <cstdint>
#include <vector>

namespace {

// Builds CSR row pointers and column indices from flat edge pairs,
// deduplicated via packed (from << 32 | to) keys sorted ascending.
bool build_csr(const uint32_t* edges, uint64_t edge_count, uint32_t node_count,
               std::vector<uint64_t>& packed_sorted, std::vector<uint64_t>& row_ptr,
               std::vector<uint32_t>& cols) {
    packed_sorted.clear();
    packed_sorted.reserve(static_cast<size_t>(edge_count));
    for (uint64_t i = 0; i < edge_count; ++i) {
        const uint32_t from = edges[i * 2];
        const uint32_t to = edges[i * 2 + 1];
        if (from >= node_count || to >= node_count) {
            return false;
        }
        packed_sorted.push_back((static_cast<uint64_t>(from) << 32) | to);
    }
    std::sort(packed_sorted.begin(), packed_sorted.end());
    packed_sorted.erase(std::unique(packed_sorted.begin(), packed_sorted.end()),
                        packed_sorted.end());
    row_ptr.assign(static_cast<size_t>(node_count) + 1, 0);
    cols.clear();
    cols.reserve(packed_sorted.size());
    for (uint64_t packed : packed_sorted) {
        const uint32_t from = static_cast<uint32_t>(packed >> 32);
        row_ptr[from + 1] += 1;
        cols.push_back(static_cast<uint32_t>(packed & 0xFFFFFFFFu));
    }
    for (uint32_t node = 0; node < node_count; ++node) {
        row_ptr[node + 1] += row_ptr[node];
    }
    return true;
}

}  // namespace

int32_t ravel_probe_csr_build(const uint32_t* edges, uint64_t edge_count, uint32_t node_count,
                              uint64_t* out_row_ptr, uint32_t* out_cols, uint64_t out_col_cap,
                              uint64_t* out_col_count) {
    if (out_row_ptr == nullptr || out_col_count == nullptr) {
        return -1;
    }
    if (edge_count > 0 && edges == nullptr) {
        return -2;
    }
    if (node_count == 0 || node_count > 1000000) {
        return -5;
    }
    if (edge_count > 0 && out_cols == nullptr) {
        return -1;
    }
    std::vector<uint64_t> packed;
    std::vector<uint64_t> row_ptr;
    std::vector<uint32_t> cols;
    if (!build_csr(edges, edge_count, node_count, packed, row_ptr, cols)) {
        return -5;
    }
    if (cols.size() > out_col_cap) {
        return -5;
    }
    for (uint64_t i = 0; i <= node_count; ++i) {
        out_row_ptr[i] = row_ptr[static_cast<size_t>(i)];
    }
    for (uint64_t i = 0; i < cols.size(); ++i) {
        out_cols[i] = cols[static_cast<size_t>(i)];
    }
    *out_col_count = cols.size();
    return 0;
}

int32_t ravel_probe_dominators(const uint32_t* edges, uint64_t edge_count, uint32_t node_count,
                               uint32_t entry, uint64_t* out_bits, uint64_t words_per_node) {
    if (out_bits == nullptr) {
        return -1;
    }
    if (edge_count > 0 && edges == nullptr) {
        return -2;
    }
    if (node_count == 0 || node_count > 8192 || entry >= node_count) {
        return -5;
    }
    const uint64_t expected_words = (node_count + 63) / 64;
    if (words_per_node != expected_words) {
        return -5;
    }
    std::vector<uint64_t> packed;
    std::vector<uint64_t> row_ptr;
    std::vector<uint32_t> cols;
    if (!build_csr(edges, edge_count, node_count, packed, row_ptr, cols)) {
        return -5;
    }
    const size_t n = node_count;
    const size_t w = static_cast<size_t>(words_per_node);
    // Predecessor lists from CSR.
    std::vector<std::vector<uint32_t>> preds(n);
    for (uint32_t from = 0; from < node_count; ++from) {
        for (uint64_t k = row_ptr[from]; k < row_ptr[from + 1]; ++k) {
            preds[cols[static_cast<size_t>(k)]].push_back(from);
        }
    }
    // Reachable set from entry (DFS over CSR).
    std::vector<char> reachable(n, 0);
    std::vector<uint32_t> stack;
    stack.push_back(entry);
    reachable[entry] = 1;
    while (!stack.empty()) {
        const uint32_t node = stack.back();
        stack.pop_back();
        for (uint64_t k = row_ptr[node]; k < row_ptr[node + 1]; ++k) {
            const uint32_t succ = cols[static_cast<size_t>(k)];
            if (reachable[succ] == 0) {
                reachable[succ] = 1;
                stack.push_back(succ);
            }
        }
    }
    std::vector<uint64_t> dom(n * w, 0);
    auto bit_set = [&](std::vector<uint64_t>& bits, uint32_t node) {
        bits[static_cast<size_t>(node) * w + node / 64] |= (1ull << (node % 64));
    };
    for (uint32_t node = 0; node < node_count; ++node) {
        if (node == entry) {
            bit_set(dom, node);
        } else if (reachable[node] != 0) {
            for (size_t word = 0; word < w; ++word) {
                dom[static_cast<size_t>(node) * w + word] = ~0ull;
            }
        }
    }
    auto dom_bits = [&](uint32_t node) -> uint64_t* {
        return &dom[static_cast<size_t>(node) * w];
    };
    bool changed = true;
    while (changed) {
        changed = false;
        for (uint32_t node = 0; node < node_count; ++node) {
            if (node == entry || reachable[node] == 0) {
                continue;
            }
            bool first = true;
            std::vector<uint64_t> next(w, 0);
            for (uint32_t pred : preds[node]) {
                if (reachable[pred] == 0) {
                    continue;
                }
                const uint64_t* pred_bits = dom_bits(pred);
                if (first) {
                    for (size_t word = 0; word < w; ++word) {
                        next[word] = pred_bits[word];
                    }
                    first = false;
                } else {
                    for (size_t word = 0; word < w; ++word) {
                        next[word] &= pred_bits[word];
                    }
                }
            }
            if (first) {
                continue;
            }
            // The candidate set includes the node itself; comparing
            // without it oscillates forever between two sets.
            next[node / 64] |= (1ull << (node % 64));
            uint64_t* bits = dom_bits(node);
            bool same = true;
            for (size_t word = 0; word < w; ++word) {
                if (next[word] != bits[word]) {
                    same = false;
                    break;
                }
            }
            if (!same) {
                for (size_t word = 0; word < w; ++word) {
                    bits[word] = next[word];
                }
                changed = true;
            }
        }
    }
    for (size_t i = 0; i < n * w; ++i) {
        out_bits[i] = dom[i];
    }
    return 0;
}

int32_t ravel_probe_bfs_levels(const uint32_t* edges, uint64_t edge_count, uint32_t node_count,
                               uint32_t entry, uint32_t* out_levels) {
    if (out_levels == nullptr) {
        return -1;
    }
    if (edge_count > 0 && edges == nullptr) {
        return -2;
    }
    if (node_count == 0 || node_count > 1000000 || entry >= node_count) {
        return -5;
    }
    std::vector<uint64_t> packed;
    std::vector<uint64_t> row_ptr;
    std::vector<uint32_t> cols;
    if (!build_csr(edges, edge_count, node_count, packed, row_ptr, cols)) {
        return -5;
    }
    for (uint32_t node = 0; node < node_count; ++node) {
        out_levels[node] = 0xFFFFFFFFu;
    }
    std::vector<uint32_t> queue;
    queue.reserve(node_count);
    queue.push_back(entry);
    out_levels[entry] = 0;
    for (size_t head = 0; head < queue.size(); ++head) {
        const uint32_t node = queue[head];
        for (uint64_t k = row_ptr[node]; k < row_ptr[node + 1]; ++k) {
            const uint32_t succ = cols[static_cast<size_t>(k)];
            if (out_levels[succ] == 0xFFFFFFFFu) {
                out_levels[succ] = out_levels[node] + 1;
                queue.push_back(succ);
            }
        }
    }
    return 0;
}

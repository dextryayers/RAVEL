/* RAVEL graph engine kernels — C++ (PLAN-C-CPP NCC-07, round 3).
 *
 * CSR construction, iterative bitset dominators, BFS layering, strongly
 * connected components (iterative Kosaraju), and natural-loop body
 * extraction over directed graphs given as flat edge pairs. All kernels
 * are stateless, allocate only bounded internal workspace, and
 * revalidate endpoint ranges before touching output buffers. Dominator
 * sets are returned as flattened bitsets (node_count x words);
 * unreachable nodes get empty sets, mirroring the Rust control-flow
 * analysis semantics. */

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

namespace {

// True when `header` is on the immediate-dominator chain of `node`
// (including node itself). idom[root] == root terminates the walk;
// idom[node] == -1 marks unreachable nodes, which never dominate.
bool dominates_via_idom(const std::vector<int32_t>& idom, uint32_t header, uint32_t node) {
    const uint32_t n = static_cast<uint32_t>(idom.size());
    int32_t cur = static_cast<int32_t>(node);
    for (uint32_t steps = 0; steps <= n && cur >= 0; ++steps) {
        if (static_cast<uint32_t>(cur) == header) {
            return true;
        }
        const int32_t next = idom[static_cast<size_t>(cur)];
        if (next == cur) {
            break;
        }
        cur = next;
    }
    return false;
}

struct LoopAccum {
    uint32_t header;
    std::vector<char> in_body;
};

}  // namespace

int32_t ravel_probe_scc(const uint32_t* edges, uint64_t edge_count, uint32_t node_count,
                        uint32_t* out_component, uint32_t* out_count) {
    if (out_component == nullptr || out_count == nullptr) {
        return -1;
    }
    if (edge_count > 0 && edges == nullptr) {
        return -2;
    }
    if (node_count == 0 || node_count > 1000000) {
        return -5;
    }
    std::vector<uint64_t> packed;
    std::vector<uint64_t> row_fwd;
    std::vector<uint32_t> cols_fwd;
    if (!build_csr(edges, edge_count, node_count, packed, row_fwd, cols_fwd)) {
        return -5;
    }
    std::vector<uint32_t> rev_edges;
    rev_edges.reserve(static_cast<size_t>(edge_count) * 2);
    for (uint64_t i = 0; i < edge_count; ++i) {
        rev_edges.push_back(edges[i * 2 + 1]);
        rev_edges.push_back(edges[i * 2]);
    }
    std::vector<uint64_t> packed_rev;
    std::vector<uint64_t> row_rev;
    std::vector<uint32_t> cols_rev;
    if (!build_csr(rev_edges.data(), edge_count, node_count, packed_rev, row_rev, cols_rev)) {
        return -5;
    }
    const size_t n = node_count;
    // Kosaraju pass 1: finish order on the forward graph (iterative DFS).
    std::vector<char> visited(n, 0);
    std::vector<uint32_t> order;
    order.reserve(n);
    std::vector<std::pair<uint32_t, bool>> stack;
    for (uint32_t start = 0; start < node_count; ++start) {
        if (visited[start] != 0) {
            continue;
        }
        stack.clear();
        stack.emplace_back(start, false);
        while (!stack.empty()) {
            const std::pair<uint32_t, bool> top = stack.back();
            stack.pop_back();
            const uint32_t node = top.first;
            if (top.second) {
                order.push_back(node);
                continue;
            }
            if (visited[node] != 0) {
                continue;
            }
            visited[node] = 1;
            stack.emplace_back(node, true);
            for (uint64_t k = row_fwd[node]; k < row_fwd[node + 1]; ++k) {
                stack.emplace_back(cols_fwd[static_cast<size_t>(k)], false);
            }
        }
    }
    // Kosaraju pass 2: label components on the reversed graph in reverse
    // finish order. Component ids are assigned deterministically because
    // both CSR column lists are sorted and traversal order is fixed.
    for (uint32_t node = 0; node < node_count; ++node) {
        out_component[node] = 0xFFFFFFFFu;
    }
    uint32_t component_count = 0;
    std::vector<uint32_t> dfs;
    for (size_t oi = order.size(); oi > 0; --oi) {
        const uint32_t root = order[oi - 1];
        if (out_component[root] != 0xFFFFFFFFu) {
            continue;
        }
        dfs.clear();
        dfs.push_back(root);
        out_component[root] = component_count;
        while (!dfs.empty()) {
            const uint32_t node = dfs.back();
            dfs.pop_back();
            for (uint64_t k = row_rev[node]; k < row_rev[node + 1]; ++k) {
                const uint32_t pred = cols_rev[static_cast<size_t>(k)];
                if (out_component[pred] == 0xFFFFFFFFu) {
                    out_component[pred] = component_count;
                    dfs.push_back(pred);
                }
            }
        }
        component_count += 1;
    }
    *out_count = component_count;
    return 0;
}

int32_t ravel_probe_natural_loops(const uint32_t* edges, uint64_t edge_count, uint32_t node_count,
                                  const int32_t* idom, uint64_t* out_pairs, uint64_t out_cap,
                                  uint64_t* out_total, int32_t* out_truncated) {
    if (out_total == nullptr || out_truncated == nullptr) {
        return -1;
    }
    if (out_cap > 0 && out_pairs == nullptr) {
        return -1;
    }
    if (idom == nullptr) {
        return -2;
    }
    if (edge_count > 0 && edges == nullptr) {
        return -2;
    }
    if (node_count == 0 || node_count > 8192) {
        return -5;
    }
    std::vector<int32_t> idom_owned(idom, idom + node_count);
    for (uint32_t node = 0; node < node_count; ++node) {
        const int32_t parent = idom_owned[node];
        if (parent < -1 || parent >= static_cast<int32_t>(node_count)) {
            return -5;
        }
    }
    std::vector<uint64_t> packed;
    std::vector<uint64_t> row_ptr;
    std::vector<uint32_t> cols;
    if (!build_csr(edges, edge_count, node_count, packed, row_ptr, cols)) {
        return -5;
    }
    const size_t n = node_count;
    std::vector<std::vector<uint32_t>> preds(n);
    for (uint32_t from = 0; from < node_count; ++from) {
        for (uint64_t k = row_ptr[from]; k < row_ptr[from + 1]; ++k) {
            preds[cols[static_cast<size_t>(k)]].push_back(from);
        }
    }
    std::vector<LoopAccum> loops;
    std::vector<char> in_body(n, 0);
    std::vector<uint32_t> stack;
    for (uint32_t latch = 0; latch < node_count; ++latch) {
        // Unreachable nodes (idom -1) can never form back-edges, not even
        // self-loops: dominance is undefined outside the reachable set.
        if (idom_owned[latch] == -1) {
            continue;
        }
        for (uint64_t k = row_ptr[latch]; k < row_ptr[latch + 1]; ++k) {
            const uint32_t header = cols[static_cast<size_t>(k)];
            if (idom_owned[header] == -1) {
                continue;
            }
            if (!dominates_via_idom(idom_owned, header, latch)) {
                continue;
            }
            std::fill(in_body.begin(), in_body.end(), static_cast<char>(0));
            in_body[header] = 1;
            in_body[latch] = 1;
            if (latch != header) {
                stack.clear();
                stack.push_back(latch);
                while (!stack.empty()) {
                    const uint32_t node = stack.back();
                    stack.pop_back();
                    for (uint32_t pred : preds[node]) {
                        if (in_body[pred] == 0) {
                            in_body[pred] = 1;
                            if (pred != header) {
                                stack.push_back(pred);
                            }
                        }
                    }
                }
            }
            bool merged = false;
            for (LoopAccum& acc : loops) {
                if (acc.header == header) {
                    for (size_t node = 0; node < n; ++node) {
                        if (in_body[node] != 0) {
                            acc.in_body[node] = 1;
                        }
                    }
                    merged = true;
                    break;
                }
            }
            if (!merged) {
                LoopAccum acc;
                acc.header = header;
                acc.in_body = in_body;
                loops.push_back(std::move(acc));
            }
        }
    }
    std::sort(loops.begin(), loops.end(),
              [](const LoopAccum& a, const LoopAccum& b) { return a.header < b.header; });
    uint64_t total = 0;
    for (const LoopAccum& acc : loops) {
        for (size_t node = 0; node < n; ++node) {
            if (acc.in_body[node] != 0) {
                total += 1;
            }
        }
    }
    uint64_t written = 0;
    if (out_pairs != nullptr && out_cap > 0) {
        for (const LoopAccum& acc : loops) {
            for (uint32_t node = 0; node < node_count && written < out_cap; ++node) {
                if (acc.in_body[node] != 0) {
                    out_pairs[written * 2] = acc.header;
                    out_pairs[written * 2 + 1] = node;
                    written += 1;
                }
            }
            if (written >= out_cap) {
                break;
            }
        }
    }
    *out_total = total;
    *out_truncated = total > out_cap ? 1 : 0;
    return 0;
}

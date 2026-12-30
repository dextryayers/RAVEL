/* RAVEL printable-string scanning — pure-C kernels (PLAN-C-CPP NCC-02).
 *
 * Finds runs of printable ASCII (0x20..=0x7E) and UTF-16LE units whose low
 * byte is printable ASCII and whose high byte is zero. Results are written
 * as interleaved (offset, length) u64 pairs into a caller-provided buffer:
 * ASCII lengths are in bytes, UTF-16 lengths are in code units. When more
 * runs exist than the buffer holds, *out_truncated is set to 1 and the
 * first out_cap runs are returned. Stateless; no allocation. */

#include <stddef.h>

#include "ravel_probe.h"

static int32_t scan_ascii(const uint8_t* data, uint64_t len, uint64_t min_len,
                          uint64_t* out_pairs, uint64_t out_cap,
                          uint64_t* out_written, int32_t* out_truncated) {
    uint64_t written = 0;
    int32_t truncated = 0;
    uint64_t i = 0;
    while (i < len) {
        if (data[i] < 0x20 || data[i] > 0x7E) {
            i += 1;
            continue;
        }
        uint64_t start = i;
        while (i < len && data[i] >= 0x20 && data[i] <= 0x7E) {
            i += 1;
        }
        uint64_t run = i - start;
        if (run >= min_len) {
            if (written < out_cap) {
                out_pairs[written * 2] = start;
                out_pairs[written * 2 + 1] = run;
                written += 1;
            } else {
                truncated = 1;
            }
        }
    }
    *out_written = written;
    *out_truncated = truncated;
    return 0;
}

static int32_t scan_utf16le(const uint8_t* data, uint64_t len, uint64_t min_len,
                            uint64_t* out_pairs, uint64_t out_cap,
                            uint64_t* out_written, int32_t* out_truncated) {
    uint64_t written = 0;
    int32_t truncated = 0;
    uint64_t i = 0;
    while (i + 1 < len) {
        if (data[i] < 0x20 || data[i] > 0x7E || data[i + 1] != 0) {
            i += 1;
            continue;
        }
        uint64_t start = i;
        uint64_t units = 0;
        while (i + 1 < len && data[i] >= 0x20 && data[i] <= 0x7E && data[i + 1] == 0) {
            i += 2;
            units += 1;
        }
        if (units >= min_len) {
            if (written < out_cap) {
                out_pairs[written * 2] = start;
                out_pairs[written * 2 + 1] = units;
                written += 1;
            } else {
                truncated = 1;
            }
        }
    }
    *out_written = written;
    *out_truncated = truncated;
    return 0;
}

static int32_t scan_common(const uint8_t* data, uint64_t len, uint64_t min_len,
                           uint64_t* out_pairs, uint64_t out_cap,
                           uint64_t* out_written, int32_t* out_truncated, int utf16) {
    if (out_pairs == NULL || out_written == NULL || out_truncated == NULL) {
        return -1;
    }
    if (len > 0 && data == NULL) {
        return -2;
    }
    if (min_len == 0 || out_cap == 0) {
        return -5;
    }
    *out_written = 0;
    *out_truncated = 0;
    if (len == 0) {
        return 0;
    }
    return utf16 ? scan_utf16le(data, len, min_len, out_pairs, out_cap, out_written, out_truncated)
                 : scan_ascii(data, len, min_len, out_pairs, out_cap, out_written, out_truncated);
}

int32_t ravel_probe_ascii_strings(const uint8_t* data, uint64_t len, uint64_t min_len,
                                  uint64_t* out_pairs, uint64_t out_cap,
                                  uint64_t* out_written, int32_t* out_truncated) {
    return scan_common(data, len, min_len, out_pairs, out_cap, out_written, out_truncated, 0);
}

int32_t ravel_probe_utf16le_strings(const uint8_t* data, uint64_t len, uint64_t min_len,
                                    uint64_t* out_pairs, uint64_t out_cap,
                                    uint64_t* out_written, int32_t* out_truncated) {
    return scan_common(data, len, min_len, out_pairs, out_cap, out_written, out_truncated, 1);
}

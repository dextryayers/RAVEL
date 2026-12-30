/* RAVEL byte checksums & histogram — pure-C kernels behind the probe ABI.
 *
 * Stateless and allocation-free (PLAN-C-CPP NCC-02): Adler-32 for binary
 * section fingerprints, FNV-1a 64-bit for fast non-cryptographic hashing,
 * and a 256-bucket byte histogram for entropy/classification consumers.
 * Nothing here is a cryptographic primitive. */

#include <stddef.h>
#include <string.h>

#include "ravel_probe.h"

#define RAVEL_ADLER_MOD 65521u
#define RAVEL_ADLER_NMAX 5552u

int32_t ravel_probe_adler32(const uint8_t* data, uint64_t len, uint32_t* out) {
    if (out == NULL) {
        return -1;
    }
    if (len > 0 && data == NULL) {
        return -2;
    }
    uint32_t a = 1;
    uint32_t b = 0;
    uint64_t i = 0;
    while (i < len) {
        uint64_t chunk = len - i;
        if (chunk > RAVEL_ADLER_NMAX) {
            chunk = RAVEL_ADLER_NMAX;
        }
        for (uint64_t j = 0; j < chunk; ++j) {
            a += data[i + j];
            b += a;
        }
        a %= RAVEL_ADLER_MOD;
        b %= RAVEL_ADLER_MOD;
        i += chunk;
    }
    *out = (b << 16) | a;
    return 0;
}

int32_t ravel_probe_fnv1a64(const uint8_t* data, uint64_t len, uint64_t* out) {
    if (out == NULL) {
        return -1;
    }
    if (len > 0 && data == NULL) {
        return -2;
    }
    uint64_t hash = 14695981039346656037ull;
    for (uint64_t i = 0; i < len; ++i) {
        hash ^= (uint64_t)data[i];
        hash *= 1099511628211ull;
    }
    *out = hash;
    return 0;
}

int32_t ravel_probe_byte_histogram(const uint8_t* data, uint64_t len, uint64_t* out_counts) {
    if (out_counts == NULL) {
        return -1;
    }
    if (len > 0 && data == NULL) {
        return -2;
    }
    memset(out_counts, 0, 256 * sizeof(uint64_t));
    for (uint64_t i = 0; i < len; ++i) {
        out_counts[data[i]] += 1;
    }
    return 0;
}

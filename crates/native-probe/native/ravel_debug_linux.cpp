/* RAVEL Linux debug helper — C++ (PLAN-C-CPP NCC-09.02).
 *
 * Minimal ptrace attach/register-read/detach surface for the consent-gated
 * debugger seams. This TU is Linux-only and performs only the requested
 * primitive: the decision to attach, to whom, and whether execution may
 * resume belongs to the Rust SessionController/sandbox layer, never here.
 * Callers must hold an approved ConsentRecord before invoking attach.
 *
 * Error codes follow the probe ABI contract; -6 = backend/ptrace failure
 * (permission denied, no such process, unsupported architecture). */

#if defined(__linux__)

#include "ravel_probe.h"

#include <csignal>
#include <cstdint>
#include <sys/ptrace.h>
#include <sys/types.h>
#include <sys/user.h>
#include <sys/wait.h>
#include <unistd.h>

namespace {

bool wait_stopped(pid_t pid) {
    int status = 0;
    return waitpid(pid, &status, 0) == pid && WIFSTOPPED(status);
}

}  // namespace

int32_t ravel_debug_attach(int32_t pid) {
    if (pid <= 0) {
        return -5;
    }
    if (ptrace(PTRACE_ATTACH, static_cast<pid_t>(pid), nullptr, nullptr) != 0) {
        return -6;
    }
    return wait_stopped(static_cast<pid_t>(pid)) ? 0 : -6;
}

int32_t ravel_debug_read_regs(int32_t pid, uint64_t* out_values, uint32_t out_cap,
                              uint32_t* out_count) {
    if (out_values == nullptr || out_count == nullptr) {
        return -1;
    }
    if (pid <= 0) {
        return -5;
    }
#if defined(__x86_64__)
    user_regs_struct regs{};
    if (ptrace(PTRACE_GETREGS, static_cast<pid_t>(pid), nullptr, &regs) != 0) {
        return -6;
    }
    const uint64_t values[16] = {regs.r15, regs.r14, regs.r13, regs.r12, regs.rbp, regs.rbx,
                                 regs.r11, regs.r10, regs.r9,  regs.r8,  regs.rax, regs.rcx,
                                 regs.rdx, regs.rsi, regs.rdi, regs.rip};
    const uint32_t total = 16;
    const uint32_t copied = out_cap < total ? out_cap : total;
    for (uint32_t i = 0; i < copied; ++i) {
        out_values[i] = values[i];
    }
    *out_count = total;
    return 0;
#else
    (void)out_values;
    (void)out_cap;
    *out_count = 0;
    return -6;
#endif
}

int32_t ravel_debug_detach(int32_t pid, int32_t resume) {
    if (pid <= 0) {
        return -5;
    }
    const long signal = resume != 0 ? 0 : SIGSTOP;
    return ptrace(PTRACE_DETACH, static_cast<pid_t>(pid), nullptr, reinterpret_cast<void*>(signal)) == 0
               ? 0
               : -6;
}

#endif  // defined(__linux__)

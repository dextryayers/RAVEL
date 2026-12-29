/* Golden decode fixture (AArch64). Assemble:
 *   clang -target aarch64-linux-gnu -c asm-aarch64.s -o asm-aarch64.o */
    .text
    .globl sample_fn
    .type sample_fn, @function
sample_fn:
    stp x29, x30, [sp, #-16]!
    mov x29, sp
    add w0, w0, #1
    ldp x29, x30, [sp], #16
    ret
    .size sample_fn, .-sample_fn

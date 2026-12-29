/* Golden decode fixture (x86-64). Assemble:
 *   clang -target x86_64-linux-gnu -c asm-x86_64.s -o asm-x86_64.o
 * .text bytes are embedded as constants in architecture-x86 tests. */
    .text
    .globl sample_fn
    .type sample_fn, @function
sample_fn:
    push %rbp
    mov %rsp, %rbp
    sub $16, %rsp
    mov %edi, -4(%rbp)
    lea msg(%rip), %rdi
    call puts@PLT
    nop
    leave
    ret
    .size sample_fn, .-sample_fn

    .section .rodata
msg:
    .asciz "sample"

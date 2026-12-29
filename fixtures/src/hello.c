/* Licence-clean fixture source (RAVEL-owned, CC0). Built in CI/dev into
 * fixtures/bin/hello-elf (with -g DWARF), hello-elf-stripped, hello-elf.o,
 * hello-pe.exe (mingw), hello-coff.obj, hello-mach-o.o (clang cross). */
/* No libc headers: keeps cross builds (Mach-O/AArch64) hermetic. */
int printf(const char *fmt, ...);

static int helper_add(int a, int b) {
    return a + b + 1;
}

int main(void) {
    const char *msg = "ravel-fixture-token";
    int total = helper_add(20, 22);
    printf("%s %d\n", msg, total);
    return 0;
}

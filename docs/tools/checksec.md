# checksec

**What it does:** Reports which exploit protections a binary was built with.

**Use it when:** you are about to work on a pwn challenge and need to know what is on: NX, PIE, stack canary, RELRO.

**Skip it when:** the binary is not an ELF, or you only need to read what it does (use `rea` or `objdump`).

**Commands:**
- `checksec --file=FILE`

**Reading the output:** `NX enabled`: the stack is not executable, so no shellcode on the stack. `PIE enabled`: addresses move each run, so you need a leak. `Canary found`: overflows need a leak or bypass. `Full RELRO`: no GOT overwrite. `No canary, No PIE, NX off` is the easy case.

**Pitfalls:** It describes build flags, not whether the bug is exploitable. ASLR in the kernel is separate and not reported here.

**Next:** Pick the technique from the table above: ret2win, ROP, GOT overwrite, shellcode. Then use `gdb` to find offsets and `rea` or `objdump` to find the bug.

# ltrace

**What it does:** Shows the library calls a program makes while it runs, with their arguments.

**Use it when:** a program compares your input to a secret: `ltrace` often shows `strcmp("your input", "the password")` directly.

**Skip it when:** the program is statically linked (no library calls to see) or it must not be run.

**Commands:**
- `ltrace ./FILE ARGS`
- `ltrace -s 200 ./FILE ARGS` (show longer strings)
- `ltrace -e strcmp+strncmp ./FILE` (only those calls)

**Reading the output:** Look at `strcmp`, `strncmp`, `memcmp`, `getenv`, `fopen` and their arguments. The right-hand argument of a compare is often the expected value.

**Pitfalls:** It runs the program: isolate unknown binaries. It cannot see calls the binary makes without libc (static builds, direct syscalls); use `strace` for syscalls. Some binaries detect tracing and behave differently.

**Next:** Secret found: feed it to the program. No library calls: `strace` or `rea`.

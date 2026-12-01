# rea

**What it does:** A reverse engineering command line tool built on Ghidra. `rea decompile` turns a function into readable C-like code.

**Use it when:** you need to understand what a function does, not just its assembly: password checks, crypto routines, parsing logic.

**Skip it when:** you only need strings, imports or headers (`strings`, `objdump` are faster).

**Commands:**
- `rea analyze FILE` (overview of the program)
- `rea decompile ./FILE main --filter-output normalized_result` (decompile `main`)
- `rea decompile ./FILE 0x401136` (by address)
- `rea --help` (all commands)

**Reading the output:** Read the decompiled C for compares against constants or strings, loops that transform input, calls to `system` or crypto functions. Variable names are guessed (`local_28`, `param_1`); rename them in your head.

**Pitfalls:** Ghidra analysis is slow on the first run and uses a lot of memory. Decompiler output is an approximation: confirm against `objdump` when it looks odd. Give a procedure name or address, or it will not know what to decompile.

**Next:** Found the check: work out the expected input, then test it with `ltrace` or `gdb`. Need to debug it: `gdb`.

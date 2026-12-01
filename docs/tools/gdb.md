# gdb

**What it does:** The GNU debugger: runs a program under your control, with breakpoints, memory and register inspection.

**Use it when:** you need to see runtime values: stack layout, register contents, the exact offset of a crash, or a value computed at run time.

**Skip it when:** static analysis answers the question (`rea`, `objdump`), or the binary is untrusted and not isolated.

**Commands:**
- Interactive only: use the terminal tab, not a one-shot command.
- `gdb ./FILE`, then `break main`, `run`, `info registers`, `x/40gx $rsp`, `disassemble`
- `gdb -batch -ex 'info functions' ./FILE` (non-interactive, safe for one-shot)

**Reading the output:** After a crash, `info registers` and `x/gx $rsp` show what you control. Cyclic patterns (from pwntools) tell you the exact offset to the saved return address.

**Pitfalls:** It runs the program: only do so on something you trust or in the isolated environment. One-shot commands that start an interactive session will hang. Pwndbg or GEF plugins change the prompt and output.

**Next:** Offset found: build the exploit with pwntools. Need protections first: `checksec`. Need pseudo-C: `rea`.

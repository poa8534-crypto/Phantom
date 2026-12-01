# objdump

**What it does:** Disassembles code and lists headers, sections and symbols of binaries.

**Use it when:** you need raw assembly, the list of imported functions, or section layout, and want a fast, scriptable answer.

**Skip it when:** you want readable pseudo-C. Use `rea decompile` for that.

**Commands:**
- `objdump -d -Mintel FILE` (disassemble, Intel syntax)
- `objdump -d -Mintel FILE | grep -A30 '<main>:'` (one function)
- `objdump -T FILE` (dynamic symbols: imports)
- `objdump -x FILE` (all headers)
- `objdump -s -j .rodata FILE` (dump a section)

**Reading the output:** Imports like `gets`, `strcpy`, `system`, `strcmp` point at bugs or password checks. In `main`, look for `cmp` followed by `jne` or `je`: that is usually the check you must satisfy.

**Pitfalls:** Output is long: always narrow with grep or `-j`. A stripped binary has no function names; start at the entry point or at calls to known library functions.

**Next:** Want pseudo-C: `rea decompile`. Want to watch it run: `gdb` or `ltrace`. Interesting constants: `strings` or `-s -j .rodata`.

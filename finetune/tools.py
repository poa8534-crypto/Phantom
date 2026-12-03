"""Tool-use tier: the model may write a Python block; we run it in a sandbox and show the output, up to MAX_TURNS times.

The point: small models decode wrongly "in their heads" (see the 0/60 held-out results); with a code tool the
decoding is done by the interpreter and the model only has to write the script and read the result."""
import re
import subprocess

TOOL_SYSTEM = ("You are a careful CTF assistant on an authorised practice challenge. You may run Python 3 (standard library only, "
               "no network) by writing ONE ```python code block and nothing after it; the output is returned to you. "
               "Use code to decode, convert and search instead of working it out by hand, and print what you find. "
               "When you have the answer, reply with one short line of explanation and a final line: FLAG: <the flag>. "
               "If it cannot be solved, say so instead of guessing.")
MAX_TURNS = 4
BLOCK = re.compile(r"```(?:python|py)?\s*\n(.*?)```", re.S)


def run_code(code, timeout=6):
    """Run code with no network and a read-only filesystem. Returns at most 1500 characters of output."""
    cmd = ["bwrap", "--unshare-all", "--die-with-parent", "--ro-bind", "/usr", "/usr", "--symlink", "usr/bin", "/bin",
           "--symlink", "usr/lib", "/lib", "--symlink", "usr/lib64", "/lib64", "--proc", "/proc", "--dev", "/dev",
           "--tmpfs", "/tmp", "python3", "-I", "-c", code]
    try:
        p = subprocess.run(cmd, capture_output=True, text=True, timeout=timeout)
        out = (p.stdout + p.stderr).strip()
    except subprocess.TimeoutExpired:
        out = "timed out"
    return (out[:1500] or "(no output)")


def solve(ask, prompt, system=TOOL_SYSTEM):
    """ask(messages) -> text. Returns the full message list (system, user, assistant/user turns) and the last answer."""
    msgs = [{"role": "system", "content": system}, {"role": "user", "content": prompt}]
    for _ in range(MAX_TURNS + 1):
        text = ask(msgs).strip()
        msgs.append({"role": "assistant", "content": text})
        m = BLOCK.search(text)
        if not m or "FLAG:" in text.split("```")[-1]:
            break
        if len([x for x in msgs if x["role"] == "assistant"]) > MAX_TURNS:
            break
        msgs.append({"role": "user", "content": "OUTPUT:\n" + run_code(m.group(1))})
    return msgs, msgs[-1]["content"]

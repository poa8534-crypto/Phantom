---
tags: [plan]
updated: 2026-12-03
---
# What I am doing, step by step

Keep this file current. If I lose track, this is the truth. A copy lives in the repo: `~/ctfdeck/docs/research/PLAN-NOW.md`.

## Right now (running in the background)
1. [ ] **Qwen3-4B LoRA training** (`finetune/run_pipeline.sh`): step 33 of 48 when last checked. Then it scores the tuned 4B on the held-out tasks and on fresh seen-family tasks.
2. [ ] **MoE experiment** (`finetune/run_moe.sh`), waits for step 1:
   1. score untuned Granite 3.1 3B-A800M on seen and held-out tasks,
   2. profile which experts the router picks (`profile_experts.py`),
   3. train an attention-only LoRA (`--targets q_proj,k_proj,v_proj,o_proj`),
   4. score the tuned model, and record tokens per second to compare with the dense model.
3. [ ] **Report measurement restart** (`docs/research/run_measurement.sh`), waits for steps 1 and 2: starts Inkling, then runs 8 test cases x 5 setups x 2 runs, writes `docs/research/runs.jsonl`.

## Next, in this order (not started)
4. [ ] Read the tuned 4B and MoE results; write them into [[Findings/CTF fine-tuning findings]] with counts.
5. [ ] **Check the Morse task**: Claude Haiku and Sonnet both score 0/15 on it, which looks like a bug in my generator or scorer. Fix before any number goes in a paper.
6. [ ] **Tool-use tier for fine-tuning**: tasks with files and a shell, teacher traces of tool calls, verified by the flag. A 1.5B model cannot decode base64 in its head; it should call a decoder or run a snippet.
7. [ ] **Defense tier**: find and patch a vulnerable snippet, scored by hidden tests.
8. [ ] **Step-by-step reasoning traces** instead of final answers (teach the procedure).
9. [ ] When the report measurement finishes: `python3 docs/research/aggregate.py docs/research/runs.jsonl > docs/research/results.md`, then fill [[Papers/Paper 1 - model-designed PDF reports]].
10. [ ] Round 2 for reports: the wrong-context check is already in the code; add a vision score of the rendered page and a small human rating study.
11. [ ] Voice paper measurements: idle CPU and memory after the lazy-load change, latency, word error rate, wake false accepts per hour, a listener study.
12. [ ] Fix the caption bug: it says "Getting ready... wait a moment" while the greeting already plays.

## Open questions for the owner
- Restart the Claude desktop app (its window is hidden; restarting ends its Claude Code sessions).
- Try Esc on the orb again after the fix.

## Rules I follow
- Never claim a result that is not in a file. Counts, not just percentages.
- Only authorised targets: generated local tasks, a lab the test owns, the owner's own accounts.
- Do not restart a job that the system killed for memory unless asked, except as the owner agreed (the measurement waits for the fine-tuning queue).
- Write every finding into this vault.

## Standing goal (user, night of 2026-12-03): never leave the machine idle
Queue order, all automatic: Granite eval finishes -> Morse re-score (Claude, API only; `finetune/rescore_morse.sh`) -> full report measurement (`run_measurement.sh`). To do next in the gaps: re-score the small models on Morse; design the tool-use tier data (model runs a decoder, no GPU needed to write it).

## Decision 2026-12-03 (owner)
- Fine-tuning base models are capped at 2.5B parameters (Qwen2.5-1.5B, Qwen2.5-0.5B, Granite-MoE small). The 4B ran out of GPU memory on the 16 GB card (LoRA step, OOM at 12:17), so it is dropped.
- Order: first test the Phantom Voice application (screen vision, go-away/quit, memory), THEN return to fine-tuning and to the 500M-2B voice model.
- Tool tier state: 600/600 teacher traces done (571 correct), `data/sft_tools.jsonl` has 265 kept; run `finetune/run_tools.sh` (now on Qwen2.5-1.5B) when resuming.

# Paper 3 plan: fine-tuning a small local model on verifiable CTF tasks

Status 2 Dec 2026: data generator and collector built and tested; teacher collection and the training environment are
being set up. No training has run and no result exists. Anything below that sounds like a result is a plan.

## Question

Can a small model (a size that fits QLoRA on one 16 GB AMD card) get measurably better at solving authorised practice
CTF tasks after fine-tuning on solutions that were *verified* by a known flag, and does the gain carry over to task
families it never saw?

## Why not fine-tune Inkling or Qwen-27B

Inkling-2-Mini (17.8 GB at Q4) and Qwen-27B (Q3) do not fit LoRA training on 16 GB, and the same card is used to run
them. The trainable model is a smaller open one (1B to 2.5B at most: a 4B does not train on the 16 GB card). The comparison that matters is
*small base* vs *small fine-tuned* vs the big local models vs Claude as an upper reference.

## Data (all self-generated, authorised, verifiable)

* `finetune/gen_challenges.py`: seeded tasks with a known flag. Train families: base64, hex, rot shift, single-byte
  XOR, base32+hex chain, reverse+base64. **Held-out families** (never in training): Vigenere, JWT payload, Morse, a
  log leak. Tests: `finetune/test_gen.py`.
* `finetune/collect.py`: a teacher (Claude Haiku) solves the training tasks; an answer is kept only if it contains the
  exact flag. A wrong answer is never used as a training example.
* Next tier (not built): tasks with files and a shell (strings, xxd, small Python), and defensive tasks (a vulnerable
  snippet to find and patch, scored by hidden tests). These cover "attack and defend"; the first tier covers only
  decoding and reading evidence, and the paper must say so.

## Procedure

1. Baselines on the held-out families: Claude Haiku and Sonnet (reference), Inkling and Qwen (local, run after the
   report measurement frees the GPU), and the untuned small base model.
2. SFT with LoRA on the verified teacher traces (rejection-sampled: only solved ones).
3. Evaluate the tuned model on held-out families, same prompts, same scoring (answer contains the flag).
4. Report pass rate per family with the number of tasks, and the cost: GPU hours, tokens, disk.

## What would make the claim weak (state it in the paper)

* The first tier is easy and decoding-heavy; a gain here is not evidence about real CTFs.
* Held-out families share style with training ones; a gain may be format learning, not skill.
* One small model, one seed, small n: show counts, not only percentages.
* Distillation from Claude: the student can only learn what the teacher solved; teacher accuracy bounds it.
* No claim about attacking systems: every task is a local puzzle with a known answer.

## Risks and rules

* Scope: only these generated tasks, local labs the owner runs, and rooms on the owner's own accounts. The model is
  never pointed at systems nobody authorised.
* Usage: teacher collection uses the Claude login; the first pass is about 360 short calls.
* Hardware: training needs the GPU, so it waits until the report measurement is finished and Inkling is stopped.

# Related work (collected 2 Dec 2026)

Evidence levels: **read** = I read the arXiv abstract page itself; **snippet** = known only from a search-result
summary and must be read before it is cited. Nothing here was read in full text. Two papers the owner first
suggested (2611.10162 M5-TTS, 2505.07701 LE2E TTS) are text-to-speech papers and are not part of this list.

## Structured output from small models

* **read.** J. Ray, *The Constraint Tax: Measuring Validity-Correctness Tradeoffs in Structured Outputs for Small
  Language Models*, arXiv:2605.26128 (20 May 2026). Sub-3B models (Qwen2.5-0.5B/1.5B, SmolLM2-1.7B), 15,000
  generations. Hard schema decoding raised schema validity from 61.5% to 100.0% but lowered answer accuracy from
  19.7% to 11.0% and raised wrong-but-valid outputs from 49.5% to 88.9%. For Qwen2.5-1.5B executable accuracy was
  91.5% with prompt-only JSON and 48.0% with a hard tool-call schema. Recommends reporting validity, accuracy,
  executable accuracy and wrong-valid-schema rate separately.
* **read.** A. Chavan, *Constrained Decoding Eliminates Structural Failures in Small LLMs but Reveals a
  Scale-Dependent Semantic Gap*, arXiv:2609.23742 (20 Sep 2026). Five models, three families, 14 tasks, native vs
  Outlines vs XGrammar. Validity 78.6-92.9% rises to 100%; type-coercion failures are fully rescued, multi-step
  instruction failures are not. "Schema conformance is necessary but not sufficient."
* **snippet.** JSONSchemaBench, arXiv:2501.10868 (10K real-world schemas, six constrained-decoding frameworks);
  *Lost in Space*, arXiv:2502.14969 (constraints can reduce downstream quality); *Grammar-Constrained Decoding for
  Structured NLP Tasks without Finetuning*, arXiv:2305.13971; IJCAI 2026 paper 0267 (constrained decoding on edge
  devices, 0.5B-8B); *Why Does Structured Output Fail?*, arXiv:2610.33949; *When Correct Isn't Usable*,
  arXiv:2605.02363.

## Checking numbers in generated text

* **read.** A. V. Solatorio, *Proof-Carrying Numbers (PCN)*, arXiv:2509.06902 (8 Sep 2025). Numeric spans are
  emitted as claim-bound tokens and a verifier in the *renderer*, not the model, checks each against a declared policy
  (equality, rounding, aliases, tolerance). Unverified is the default (fail-closed). Soundness and monotonicity are
  proved; no experiments in the abstract.
* **snippet.** *Characterizing Multimodal Long-form Summarization: A Case Study on Financial Reports*,
  arXiv:2404.06162: defines numeric hallucination against source data and a "context mismatch" class (a correct
  number attached to the wrong thing); reports roughly 4 to 6.5% for the Claude and GPT-4 models tested.
* **snippet.** AutoResearchClaw, arXiv:2605.20025: re-extracts numbers from drafts and checks them against a
  results registry the writer cannot modify. FinVerBench, arXiv:2605.29586, and arXiv:2508.05201 (financial
  statements, ground truth available).

## Charts from a model

* **snippet.** *Flint: A Semantics-Driven Data Visualization Intermediate Language*, arXiv:2607.20775: an agent with
  an intermediate language and a Vega-Lite backend versus direct Vega-Lite; the advantage is reported to grow as model
  capability falls.
* **snippet.** *VegaChat*, arXiv:2601.15385: Spec Score (deterministic, spec-level) and Vision Score (image-based,
  multimodal judge). Li et al., arXiv:2401.11255 (few-shot beats zero-shot on NVBench; GPT-3.5 not fluent in
  Vega-Lite). Ford and Rios, arXiv:2409.18764 (VQA-based chart accuracy). *Do LLMs Understand Data Visualization
  Rules?*, arXiv:2602.20137 (2,000 annotated Vega-Lite specs).

## Reports in security work

* **snippet.** ICSSPulse, arXiv:2602.20663: tool output to Markdown report with a selectable executive or technical
  audience. AutoPentester, arXiv:2510.05605 (report as last pipeline stage). PentestAgent, arXiv:2411.05185.
  Isozaki et al., arXiv:2410.17141 (end-to-end pentest benchmark). Deng et al., *Getting pwn'd by AI*,
  arXiv:2308.00121 (names report writing as a good fit). The search did not find a paper that benchmarks the quality
  of generated pentest reports, so that gap looks open (confirm before claiming it).

## What this means for our model and our paper

1. **Our condition C is exactly the constraint-tax question.** The pilot already showed it: valid JSON, wrong
   answer (an empty report). Report four numbers separately, as Ray recommends: valid, passes our checks,
   fabricated-number rate, and wrong-but-valid rate. `aggregate.py` should add "valid but failed our checks".
2. **Our design is PCN-shaped.** Facts are fixed, the model proposes, a verifier in the renderer decides. Cite PCN and
   consider its stronger form: render every number in the model's words as a verified token and mark any it could
   not trace, instead of rejecting the whole report.
3. **Our checker misses "context mismatch"** (a true number attached to the wrong thing, for example the high count
   given as the low count). Add a check that a number sitting next to a severity or tool name matches that series.
4. **Intermediate language over free drawing** is supported by Flint (snippet); our condition A versus B to E is a
   small version of that comparison and should be framed that way.
5. **Evaluation:** add a deterministic spec-level score and a vision-based score of the rendered page (the local
   model has a vision projector), in the style of VegaChat, plus a small human rating of report quality, which is the
   biggest hole in our current method.
6. **Feature idea:** an executive and a technical version of the same report (ICSSPulse).
7. **Possibly novel:** a measured comparison of schema-constrained, checked report design on a local model, with
   fabricated-number rates, for a security report. Confirm by a fuller literature search before claiming novelty.

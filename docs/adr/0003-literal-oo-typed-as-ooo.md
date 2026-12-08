---
title: Literal `oo` is typed `ooo`, not by changing the `oo → ô` rule
updated: 2026-12-08
---
# Literal `oo` is typed `ooo`, not by changing the `oo → ô` rule

## Context
The corpus gate types `xoong`, `soong`, `moóc` and expects the literal `oo` back. Telex maps `oo` to `ô` (`xông`), so those words only pass if the keystrokes contain a third `o`: the reference engine's own test says `xooong → xoong` and skips double-`o` words because "these require typing `ooo` to get `oo` output". Our test converter (`vn_word_to_telex`) emitted the precomposed word as two `o` keys, so the gate measured the wrong keystrokes for this class.

## Decision
The test converter emits `ooo` for a literal `oo` sequence. The engine rule `oo → ô` stays untouched.

## Rejected options
- **Make `oo` literal whenever a coda follows.** `xoong` would pass, but `xông`, `mốc`, `người` and every `ô` word typed with two `o` would break. The ambiguity is real and Telex resolves it by the third `o`.
- **Whitelist the 20 loanwords.** It hides the converter error, adds data no source backs, and would not fix the next word of the same shape.
- **Delete the words from the corpus.** The corpus is the measurement; changing it to pass a gate is forbidden by `CONSTRAINTS.md`.

## Consequences
- After the converter fix, a word still failing is a real engine gap, not a transcription error. The spec requires that distinction in the report.
- Anyone adding a literal-`oo` word must type `ooo` in the test, or the gate will fail for the wrong reason.

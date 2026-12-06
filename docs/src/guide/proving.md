# Proving a theorem

This page proves syl, the theorem Getting started opened and read with Why, by keys. Try works on a checked library, and Getting started left prop checked. Open prop, find syl as before (`WINDOW`, `LN`, `1`, `)`) and press `ENTER`.

![The theorem screen for syl, marked with a check mark and thm: hypotheses 1 and 2, the conclusion ⊢ (φ → χ), and the keys Fold, Dist, Why and Try.](proving/theorem.png)

## Try

Press `TRACE`, the key under Try. The calculator looks for theorems that fit, and the list fills as it finds them. While it does, the title shows an ellipsis where the count goes.

![The Try screen while it fills: syl and an ellipsis in the title, the goal ⊢ (φ → χ), hyps: 2, and two rows, a1i +1 inverted and mp1i +2, with the keys Aply, Hyp, Auto, Undo and Tree.](proving/try-filling.png)

When it is done the screen looks like this.

![The Try screen: 1 open in the title, the goal ⊢ (φ → χ), hyps: 2, and the rows a1i +1 inverted, mp1i +2, mpd +2 and ax-mp +2.](proving/try.png)

The "1 open" in the title counts the goals still to prove. The top line is the goal. The "hyps: 2" counts the hypotheses of syl, which you may use. Each row is a theorem whose conclusion fits the goal, and the "+2" is the number of new goals it would leave you. The closest fit comes first.

## Aply

On Getting started, syl was proved "by mpd". Press the down arrow twice to move to mpd.

![The Try screen with the cursor on mpd, shown inverted, and the rows a1i, mp1i, mpd and ax-mp.](proving/try-mpd.png)

Press `ENTER` or `Y=`, the key under Aply.

![The Try screen with 2 open: the goal ⊢ (φ → ?1), hyps: 2, and the rows ax1w +0 inverted, ax-1 +0, a1i +1 and mp1i +2.](proving/unknown.png)

Two goals are open now. The goal reads ⊢ (φ → ?1). Mpd proves φ → χ from φ → something and φ → (that thing → χ). Nothing has said yet what the something is, so the screen writes ?1 for it. A later step fills it in.

## Hyp and Use

Press `WINDOW`, the key under Hyp, to see the hypotheses.

![The Hyp view: 2 open, the goal ⊢ (φ → ?1), hyps: 2, and the hypotheses 1. ⊢ (φ → ψ) inverted and 2. ⊢ (ψ → χ), with the first key reading Use.](proving/hyps.png)

The first, ⊢ (φ → ψ), fits the goal if ?1 is ψ. Press `ENTER` or `Y=`, the key under Use.

![The Try screen with 1 open: the goal ⊢ (φ → (ψ → χ)), hyps: 2, and the rows a1i +0 inverted, mp1i +2, mpd +2 and ax-mp +2.](proving/used.png)

One goal is open, and it reads ⊢ (φ → (ψ → χ)), with ψ where the unknown was.

## Undo

Press `TRACE`, the key under Undo, to take the last step back.

![The Try screen with 2 open and the goal ⊢ (φ → ?1) again, with the rows ax1w +0 inverted, ax-1 +0, a1i +1 and mp1i +2.](proving/undone.png)

Take the step again with `WINDOW` and `ENTER`.

## Finishing

The first row is a1i, with "+0". It would leave one goal, ⊢ (ψ → χ), and that is hypothesis 2, so the app closes it itself and nothing is left. Press `ENTER`.

![The finished screen: 0 open in the title, Proof finished, the conclusion ⊢ (φ → χ), and only the keys Undo and Tree labeled.](proving/finished.png)

## Leaving

Press `CLEAR` to go back to the theorem. Press `TRACE`, the key under Try, to see the proof again. The proof is kept when you leave Try.

![The finished screen again: 0 open, Proof finished and the conclusion ⊢ (φ → χ).](proving/kept.png)

Auto is `ZOOM` and Tree is `GRAPH`. Both show a notice, "Not available yet".

## A second proof

Now a shorter one: "and" commutes, which is ancom. Press `CLEAR` twice to get back to the list and `WINDOW` for Find. Then type ancom: `MATH` for A, `LOG` for N, `PRGM` for C, `7` for O and `÷` for M.

![The list for prop with ancom in the title: the rows ancoms inverted, pm3.22, ancom, ancomd and biancomi, each with a check mark.](proving/ancom-find.png)

The cursor lands on ancoms, the first label that starts with ancom. Press the down arrow twice, then `ENTER` to open ancom and `TRACE` for Try.

![The Try screen for ancom: 1 open, the goal ⊢ ((φ ∧ ψ) ↔ (ψ ∧ φ)), hyps: 0, and the rows impbii +2 inverted, bicomi +1, 2th +2 and bitri +2.](proving/ancom-try.png)

This time the first row is the one you need at every step. Press `ENTER` to apply impbii, which proves an equivalence from its two directions.

![The Try screen with 2 open: the goal ⊢ ((φ ∧ ψ) → (ψ ∧ φ)), and the rows pm3.22 +0 inverted, imp +1, impcom +1 and ancoms +1.](proving/ancom-first.png)

Press `ENTER` to apply pm3.22 to the first direction.

![The Try screen with 1 open: the goal ⊢ ((ψ ∧ φ) → (φ ∧ ψ)), and the same rows, pm3.22 +0 inverted.](proving/ancom-second.png)

Press `ENTER` to apply it to the other.

![The finished screen for ancom: 0 open, Proof finished and the conclusion ⊢ ((φ ∧ ψ) ↔ (ψ ∧ φ)).](proving/ancom-finished.png)

## Where next

[Examples](examples.md) shows eight proofs as goal trees.

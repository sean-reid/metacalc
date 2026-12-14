# Proving a theorem

Proving here means proving a theorem the library already holds, again, step by step. The app has no way to enter a statement of your own.

Check prop first, as in Getting started, because Aply refuses a theorem that is not checked. This page proves syl, the theorem you read there. Open prop and find syl as before: press `WINDOW`, the key under Find, then `LN`, `1` and `)`. Press `ENTER`.

![The theorem screen for syl, marked with a check mark and thm: hypotheses 1 and 2, the conclusion ⊢ (φ → χ), and the keys Fold, Dist, Why and Try.](proving/theorem.png)

## Try

Press `TRACE`, the key under Try. The calculator looks for theorems that fit, and the list fills as it finds them. While it does, the title shows an ellipsis where the count goes.

![The Try screen while it fills: syl and an ellipsis in the title, the goal ⊢ (φ → χ), hyps: 2, and two rows, a1i +1 selected and mp1i +2, with the keys Aply, Hyp, Undo and Tree.](proving/try-filling.png)

![The Try screen: 1 open in the title, the goal ⊢ (φ → χ), hyps: 2, and the rows a1i +1 selected, mp1i +2, mpd +2 and ax-mp +2.](proving/try.png)

When the title reads "1 open", the list is whole. The count is the number of goals still to prove. The top line is the goal. The line "hyps: 2" counts the hypotheses of syl, which you may use. Each row is a theorem whose conclusion fits the goal, and the "+2" is the number of goals it would leave open. The rows are in the library's own order. Theorems whose conclusion starts like the goal come first. Among those, the conclusion with the most operators comes first, and equal ones go in library order. Theorems whose conclusion is a bare variable fit any goal and come last.

A question mark before the "+2" on a row means that theorem is not checked yet. A cross means it failed its check. Press `ENTER` on one of those rows and Aply refuses. A screen titled Apply says "It has not been checked" or "It failed its check". Press `Y=`, the key under Back, to close it.

![The Try screen for syl with prop not checked: the rows a1i, mp1i and mpd with a question mark before the plus sign, and ax-mp with none.](proving/try-unchecked.png)

![The Apply screen: It has not been checked, and the key Back.](proving/try-refused.png)

`ZOOM`, the middle key, has no label on Try and does nothing.

When the goal is a bare unknown, such as ⊢ ?0, the rows read "not known yet". No theorem can be listed for a statement that is not chosen yet, and Aply refuses it too. Press `WINDOW`, the key under Hyp, and use a hypothesis, as in the next two sections.

## Aply

In Why it holds, syl was proved "by mpd". Press the down arrow twice to move to mpd.

![The Try screen with the cursor on mpd and the rows a1i, mp1i, mpd and ax-mp.](proving/try-mpd.png)

Press `ENTER` or `Y=`, the key under Aply.

![The Try screen with 2 open: the goal ⊢ (φ → ?1), hyps: 2, and the rows ax1w +0 selected, ax-1 +0, a1i +1 and mp1i +2.](proving/unknown.png)

Two goals are open now. Mpd proves ⊢ (φ → χ) from ⊢ (φ → ?1) and ⊢ (φ → (?1 → χ)), and the screen shows the first. The ?1 is an unknown. It stands for a formula that is not chosen yet, and a later step fills it in.

## Hyp and Use

Press `WINDOW`, the key under Hyp, to see the hypotheses.

![The Hyp view: 2 open, the goal ⊢ (φ → ?1), hyps: 2, and the hypotheses 1. ⊢ (φ → ψ) selected and 2. ⊢ (ψ → χ), with the first key reading Use.](proving/hyps.png)

The first, ⊢ (φ → ψ), fits the goal if ?1 is ψ. Press `ENTER` or `Y=`, the key under Use.

![The Try screen with 1 open: the goal ⊢ (φ → (ψ → χ)), hyps: 2, and the rows a1i +0 selected, mp1i +2, mpd +2 and ax-mp +2.](proving/used.png)

The first goal is closed. The one left is ⊢ (φ → (ψ → χ)), with ψ in place of ?1.

## Undo

Press `TRACE`, the key under Undo, to take the last step back.

![The Try screen with 2 open and the goal ⊢ (φ → ?1) again, with the rows ax1w +0 selected, ax-1 +0, a1i +1 and mp1i +2.](proving/undone.png)

Take the step again: press `WINDOW`, the key under Hyp, then `ENTER` or `Y=`, the key under Use.

## Finishing

The first row is a1i, with "+0". A1i needs ⊢ (ψ → χ), which is hypothesis 2, so the app closes that goal itself and none is left open. Press `ENTER` or `Y=`, the key under Aply.

![The finished screen: 0 open in the title, Proof finished, the conclusion ⊢ (φ → χ), and only the keys Undo and Tree labeled.](proving/finished.png)

## Leaving

Press `CLEAR` to go back to the theorem. Press `TRACE`, the key under Try, to see the proof again. The proof is kept when you leave Try.

![The finished screen again: 0 open, Proof finished and the conclusion ⊢ (φ → χ).](proving/kept.png)

Press `2nd` `MODE`, which is QUIT, to leave the app from any screen. Press `2nd` `ON`, which is OFF, to turn the calculator off. Both keep the proof as it stands: with at least one step it is in My proofs, and with none it leaves nothing. After OFF the calculator wakes on the home screen, not in the app. When the calculator powers itself off after a while, the proof stays open. Press `ON` and the screen comes back as it was.

## A second proof

Now a second one: "and" commutes, which is ancom. The sign ∧ means "and", and ↔ means "if and only if". Press `CLEAR` twice to get back to the list and `WINDOW`, the key under Find. Then type ancom: `MATH` for A, `LOG` for N, `PRGM` for C, `7` for O and `÷` for M.

![The list for prop with ancom in the title: the rows ancoms selected, pm3.22, ancom, ancomd and biancomi, each with a check mark.](proving/ancom-find.png)

The cursor lands on ancoms, the first label that starts with ancom. Press the down arrow twice, then `ENTER` to open ancom and `TRACE`, the key under Try.

![The Try screen for ancom: 1 open, the goal ⊢ ((φ ∧ ψ) ↔ (ψ ∧ φ)), hyps: 0, and the rows impbii +2 selected, bicomi +1, 2th +2 and bitri +2.](proving/ancom-try.png)

This time the first row is the one you need at every step. Press `ENTER` to apply impbii, which proves an "if and only if" from its two directions.

![The Try screen with 2 open: the goal ⊢ ((φ ∧ ψ) → (ψ ∧ φ)), and the rows pm3.22 +0 selected, imp +1, impcom +1 and ancoms +1.](proving/ancom-first.png)

Press `ENTER` to apply pm3.22 to the first direction.

![The Try screen with 1 open: the goal ⊢ ((ψ ∧ φ) → (φ ∧ ψ)), and the same rows, pm3.22 +0 selected.](proving/ancom-second.png)

Press `ENTER` to apply it to the other.

![The finished screen for ancom: 0 open, Proof finished and the conclusion ⊢ ((φ ∧ ψ) ↔ (ψ ∧ φ)).](proving/ancom-finished.png)

## The tree

The Tree view shows every goal of the proof so far at once, each indented under the step that made it. Try it on a1i. Press `CLEAR` twice to get back to the list and `WINDOW`, the key under Find. Then type a1i: `MATH` for A, `ALPHA` and `1` for the digit, `x²` for I. Press `ENTER` to open a1i and `TRACE`, the key under Try. Press `ENTER` to apply ax-mp, the first row, then `GRAPH`, the key under Tree.

![The Tree view of a1i with 2 open: the conclusion ⊢ (ψ → φ), under it the goals ⊢ ?0 and ⊢ (?0 → (ψ → φ)), each with a question mark, the last one selected, and the keys Go, Undo and Tree.](proving/tree-open.png)

A question mark marks a goal that is open. A check mark marks one that is finished, and a goal with no mark is partly done: you applied a theorem to it and a goal under it is still open. The cursor starts on the goal the Try screen was showing.

The up and down arrows move the cursor a row. The left and right arrows move it a page, which is six rows.

Press the up arrow to move to ⊢ ?0, then `ENTER` or `Y=`, the key under Go. Go is on the key row only when the cursor is on a goal that is open.

![The Try screen for a1i with 2 open: the goal ⊢ ?0, hyps: 1, and the words not known yet in place of the rows.](proving/tree-go.png)

Go takes you back to the Try screen with that goal in front. It adds no step to the proof, so you can prove the goals in any order. Press `WINDOW`, the key under Hyp, then `ENTER` or `Y=`, the key under Use, to close this goal with hypothesis 1. Then press `GRAPH` again.

![The Tree view of a1i with 1 open: the goal ⊢ φ with a check mark, and ⊢ (φ → (ψ → φ)) with a question mark and selected.](proving/tree-closed.png)

Press `GRAPH` or `CLEAR` to go back to the Try screen.

## My proofs

A proof is saved when you leave Try with at least one step in it. The Libraries screen lists the saved proofs in its last row, My proofs, with the number of proofs saved. Press `CLEAR` until you are back on Libraries, press the down arrow to My proofs and press `ENTER`.

![The My proofs list: 2/16 in the title, and the rows a1i with 1 step and syl with done, with the keys Open and Del.](proving/my-proofs.png)

The title counts the proofs out of 16, the most Try lets you start. Each row shows the name of the theorem and, on the right, "done" for a finished proof or the number of steps so far.

Press `ENTER` or `Y=`, the key under Open, to continue the proof in Try. Press `CLEAR` there to come back to the list.

Press `GRAPH`, the key under Del, to delete the proof. The app asks first.

![The Delete question: Delete this proof?, the name a1i and 1 step, with the keys Yes and No.](proving/my-proofs-delete.png)

`Y=`, the key under Yes, deletes it. A deleted proof is gone for good. `GRAPH`, `ENTER` and `CLEAR` all answer No and leave the proof alone.

A star before the right-hand text marks a proof that is archived in the calculator's memory menu. Open and Del both refuse any starred row with "Unarchive it first". Unarchive it in the memory menu and the star goes.

Three other rows can show up, named MP and four digits because the app cannot read the theorem from them. They count in the title too, which can then pass 16. "changed" means the library was replaced after the proof was saved. You can delete that proof but not open it. "damaged" means the saved proof can no longer be read. You can delete it too, but not open it. "not a proof" is a variable of another program that has a name like a saved proof. The app leaves it alone: Open and Del both refuse it with "Not a proof, use the memory menu".

## Where next

[Proofs on a computer](proofs-on-a-computer.md) fetches your saved proofs and turns one into a Metamath statement. [Examples](examples.md) shows eight proofs as goal trees.

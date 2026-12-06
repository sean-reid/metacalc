# Getting started

This page walks through the app on one library, propositional calculus, which the app calls prop. You read a theorem, look at its proof, and have the calculator check the whole library. Every picture is a capture of the app running.

The five keys under the screen are named by the label printed on the screen above them. The others are named as printed on the calculator.

## Libraries

When you start the app you see the libraries.

![The Libraries screen: prop, pred and ring each marked with a question mark, My proofs with 0, and the keys Open, Run and Info.](getting-started/libraries.png)

The question mark means nothing in that library is checked yet. My proofs holds the proofs you write, and there are none yet.

With prop selected, press the key under Info.

![The Info screen: prop, Propositional calculus, 779 assertions, 0 checked, 0 failed.](getting-started/info.png)

Prop has 779 assertions. Press CLEAR to go back, then ENTER to open the list.

## The list

![The list for prop: 0/779 in the title, rows wn, wi, ax-mp, ax-1 and ax-2 with a question mark each, and the line wff ¬φ under them.](getting-started/list.png)

The title shows how many assertions are checked, 0 out of 779. Each row is a label, the name of an assertion. The line under the rows is the statement of the row you are on.

Press the down arrow three times.

![The list with the cursor on ax-1 and the line ⊢ (φ → (ψ → φ)) under the rows.](getting-started/list-moved.png)

The cursor is on ax-1 and the line shows its statement. The sign ⊢ means "is provable".

## Finding a theorem

You can jump to a label by typing it. Find reads the green letters above the keys, so you do not press ALPHA. To reach syl, press the key under Find to clear anything typed, then LN for S, 1 for Y and the right parenthesis key for L.

![The list after typing syl: syl in the title, rows syl, 3syl, 4syl, mpi and mpisyl, and the line ⊢ (φ → χ) under them.](getting-started/find.png)

The cursor lands on the first label that starts with what you typed. Press ENTER to open syl.

## The theorem screen

![The theorem screen for syl, marked with a question mark and thm: hypotheses ⊢ (φ → ψ) and ⊢ (ψ → χ), conclusion ⊢ (φ → χ), and the keys Fold, Dist, Why and Try.](getting-started/theorem.png)

The title says this is a theorem, and the question mark says it is not checked. The two numbered lines are its hypotheses, which you need to have shown before you can use it. The last line is what it proves: if φ implies ψ and ψ implies χ, then φ implies χ.

The key under Fold hides the part of the statement the cursor is on, which starts on the conclusion. It helps on long statements.

![The theorem screen with the conclusion folded to ⊢ … and the hypotheses still shown.](getting-started/theorem-folded.png)

Press the key under Fold again to show it. The key under Dist lists the pairs of variables that must stand for different things. Syl has none, and the screen says so.

## Why it holds

Press the key under Why to see how syl is proved.

![The proof screen for syl, marked 1/4: the goal ⊢ (φ → χ), by mpd, and subgoals 1 ⊢ (φ → ψ), selected, and 2 ⊢ (φ → (ψ → χ)).](getting-started/why.png)

The top line is the goal, here the conclusion of syl. The line under it, "by mpd", names the theorem that proves it. That theorem needs two things shown, and they are the numbered subgoals. Press the down arrow to move to the second.

![The proof screen with subgoal 2, ⊢ (φ → (ψ → χ)), selected.](getting-started/why-second.png)

Press ENTER to step into the selected subgoal.

![The proof screen marked 3/4: the goal ⊢ (φ → (ψ → χ)), by a1i, and the subgoal ⊢ (ψ → χ).](getting-started/why-inside.png)

This goal is proved by a1i, and its one subgoal is ⊢ (ψ → χ), the second hypothesis of syl. Press the left arrow to come back up. Press CLEAR to leave the proof screen and CLEAR again to leave the theorem. A third CLEAR clears the name you typed, and a fourth takes you back to Libraries.

## Checking a library

Select prop and press the key under Run. The first time you check a library, the calculator reads it before it checks anything.

![The check screen reading the library: prop, 0/779, a partly filled bar and ON pauses.](getting-started/check-reading.png)

Then it checks one assertion after another.

![The check screen partway: Checking, 384/779 in the title, a bar about half full, the label jca, 0 failed and ON pauses.](getting-started/check-partway.png)

The title and the bar count the assertions done, and the label is the one being checked. Press ON, or the key under Stop, to pause. When every assertion is checked, the screen changes.

![The check screen when finished: All checked, 779/779, a full bar, 0 failed and the key Done.](getting-started/check-done.png)

Press the key under Done.

## The marks

![The Libraries screen after the check: prop has a check mark, pred shows 779/1171 and ring shows 779/3326.](getting-started/libraries-checked.png)

Prop has a check mark. Pred and ring show how far they are. The libraries build on each other: pred holds all 779 assertions of prop and 392 more, and ring holds those 779 and more again. Checking prop checked the 779 inside each of them, so the rest wait for their own check.

Open prop again.

![The list for prop after the check: 779/779 in the title and a check mark on every row.](getting-started/list-checked.png)

The title reads 779/779 and every row has a check mark.

## Where next

[Examples](examples.md) shows eight proofs as goal trees. A page on proving follows.

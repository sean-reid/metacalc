# Getting started

This page uses one library, propositional calculus, which the app calls prop.

The five keys under the screen are printed `Y=`, `WINDOW`, `ZOOM`, `TRACE` and `GRAPH`. The screen labels them, and the label changes from screen to screen. On the Libraries screen Open is `Y=`, Run is `WINDOW` and Info is `ZOOM`. Each press below names the key and the label above it. The other keys are named as printed on the calculator.

## Libraries

When you start the app you see the libraries, and prop is selected. Starting it erases anything you drew on the graph screen. Your variables and Y= functions stay.

![The Libraries screen: prop, pred and ring each marked with a question mark, My proofs with 0, and the keys Open, Run and Info.](getting-started/libraries.png)

Pred is predicate calculus with equality and ring is ring theory. The question mark means nothing in that library is checked yet. My proofs shows how many proofs you saved, here 0, and `ENTER` opens the list of them, which is empty for now.

Press `ZOOM`, the key under Info.

![The Info screen: prop, Propositional calculus, 779 assertions, 0 checked, 0 failed.](getting-started/info.png)

Press `CLEAR` to go back, then `ENTER` to open the list.

## The list

![The list for prop: 0/779 in the title, rows wn, wi, ax-mp, ax-1 and ax-2 with a question mark each, and the line wff ¬φ under them.](getting-started/list.png)

Each row is a label, the name of an assertion. A question mark on a row means that assertion is not checked yet. The line under the rows is the statement of the row you are on.

Press the down arrow three times.

![The list with the cursor on ax-1 and the line ⊢ (φ → (ψ → φ)) under the rows.](getting-started/list-moved.png)

The sign ⊢ means "is provable".

## Finding a theorem

You can jump to a label by typing it. Find is `WINDOW` on this screen. It reads the green letters above the keys, so a letter needs no `ALPHA`. For a digit, press `ALPHA` first, each time. To reach syl, press `WINDOW` to clear anything typed, then `LN` for S, `1` for Y and `)` for L.

![The list after typing syl: syl in the title, rows syl, 3syl, 4syl, mpi and mpisyl, and the line ⊢ (φ → χ) under them.](getting-started/find.png)

The cursor lands on the first label that starts with what you typed. Press `ENTER` to open syl.

## The theorem screen

![The theorem screen for syl, marked with a question mark and thm: hypotheses ⊢ (φ → ψ) and ⊢ (ψ → χ), conclusion ⊢ (φ → χ), and the keys Fold, Dist, Why and Try.](getting-started/theorem.png)

The two numbered lines are its hypotheses, which must already be proved before you can use it. The last line is what it proves: if φ implies ψ and ψ implies χ, then φ implies χ.

Press `Y=`, the key under Fold. It hides the part of the statement the cursor is on, which starts on the conclusion.

![The theorem screen with the conclusion folded to ⊢ and an ellipsis and the hypotheses still shown.](getting-started/theorem-folded.png)

Press `Y=` again to show it. Press `WINDOW`, the key under Dist, to list the pairs of variables that must stand for different things. Syl has none.

![The Dist screen for syl: dv 0 in the title and the word none.](getting-started/dist.png)

Press `CLEAR` to come back.

## Why it holds

Press `ZOOM`, the key under Why, to see how syl is proved.

![The proof screen for syl, marked 1/4: the goal ⊢ (φ → χ), by mpd, and subgoals 1 ⊢ (φ → ψ), selected, and 2 ⊢ (φ → (ψ → χ)).](getting-started/why.png)

The top line is the goal, here the conclusion of syl. The line under it, "by mpd", names the theorem that proves it. That theorem needs two things proved, and they are the numbered subgoals. Press the down arrow to move to the second.

![The proof screen with subgoal 2, ⊢ (φ → (ψ → χ)), selected.](getting-started/why-second.png)

Press `ENTER` to step into the selected subgoal. The title changes to 3/4, and the goal is now the subgoal you chose.

![The proof screen marked 3/4: the goal ⊢ (φ → (ψ → χ)), by a1i, and the subgoal ⊢ (ψ → χ).](getting-started/why-inside.png)

This goal is proved by a1i, and its one subgoal is ⊢ (ψ → χ), the second hypothesis of syl. Press the left arrow to come back up. Press `CLEAR` to leave the proof screen and `CLEAR` again to leave the theorem. A third `CLEAR` clears the name you typed, and a fourth takes you back to Libraries.

## Checking a library

Prop is still selected. Press `WINDOW`, the key under Run. The first time you check a library, the calculator reads it before it checks anything.

![The check screen reading the library: prop, 0/779, a partly filled bar, ON pauses and the key Stop.](getting-started/check-reading.png)

Then it checks one assertion after another.

![The check screen partway: Checking, 384/779 in the title, a bar about half full, the label jca, 0 failed, ON pauses and the key Stop.](getting-started/check-partway.png)

The label is the assertion being checked. Press `ON`, or `Y=`, the key under Stop, to pause. That takes you back to Libraries with the library still selected. Press `WINDOW`, the key under Run, again to go on. The check picks up at the first assertion not checked and does not read the library again, unless you paused while it was still reading. At 779/779 the screen reads All checked. That means the calculator went through every proof in prop step by step and found no mistake. Axioms, definitions and syntax rules have no proof. The app takes them as given and counts them as checked.

![The check screen when finished: All checked, 779/779, a full bar, 0 failed and the key Done.](getting-started/check-done.png)

Press `Y=`, the key under Done.

A number above 0 before "failed" means the calculator found a proof it could not follow. The last screen then reads "Check finished" in place of "All checked", and the library gets a cross on the Libraries screen. The failed assertions are the rows with a cross in that library's list. Run does not try a failed assertion again. To check everything again, press `2nd` `+` for the memory menu, choose Mem Mgmt/Del, then AppVars, select MCSTAT and press `Del`. Then run the check again. If the same assertions fail again, [open an issue](https://github.com/sean-reid/metacalc/issues) with their labels.

## The marks

![The Libraries screen after the check: prop has a check mark, pred shows 779/1171 and ring shows 779/3326.](getting-started/libraries-checked.png)

Prop has a check mark. Pred shows 779/1171 and ring shows 779/3326, so each is only partly checked. The first number counts the assertions checked, and the second counts all of them. The libraries build on each other. Pred holds prop's 779 assertions and 392 more. Ring holds pred's 1,171 and 2,155 more. Checking prop checked the 779 inside each of them, and the rest wait for their own check.

Open prop again with `ENTER`.

![The list for prop after the check: 779/779 in the title and a check mark on every row.](getting-started/list-checked.png)

## Where next

[Examples](examples.md) shows eight proofs as goal trees. [Proving a theorem](proving.md) proves syl by keys.

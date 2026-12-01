; Kind 10, the proof screen, as Proof in crates/mcui/src/screens/proof.rs draws it: one node of a theorem's
; proof, the goal, "by <label>" with the mark of what was applied, and the numbered subgoals. ENTER and RIGHT go
; into the highlighted subgoal, LEFT and F2 go up, F1 folds or unfolds the goal, F3 opens the theorem the by row
; names (nothing on "by hyp N"), UP and DOWN move through the goal's rows, the by row and the subgoals, CLEAR
; pops. The Why key of the theorem screen pushes it. The files: this one (variables, enter), screen_proof_idle.inc
; (the idle routine, the open, the walk, the find), screen_proof_build.inc (the goal build, the node tables, the
; fit), screen_proof_ready.inc (the settling of the view and the helpers), screen_proof_key.inc,
; screen_proof_draw.inc (the full draw), screen_proof_part.inc (the partial draws), screen_proof_cost.inc (the busy
; account's estimates), screen_proof_ram.inc (the `|-` id and the sizes the estimates use).
;
; Frame: screens.inc has the 16 bytes. The place is pw_find's, in reading order from 1, kept less 1 so that the
; frame the theorem screen pushes (the stage and the assertion, the rest 0) is the root. Bytes 11 to 13 are the
; parent's place from 1, 0 for the root and FFFFFFh while the find of this node has not run. The mode in bits 2 and
; 3 of byte 8 (PVW_MODE) says how the idle routine settles the view the frame names: 0 for a node ENTER went into,
; 1 for one the frame holds settled (what the settling leaves, so a pop back to this screen and a refresh after a
; power down keep the position), 2 for one LEFT went up to (the selected subgoal is then byte 15), 3 for one F1
; refits (the scroll goes to 0). The high four bits of byte 8 count the Lefts asked before the find, up to 15.
; Every enter, whether from Why, a pop, an eviction or a refresh, is the same code: it starts the open again from
; the frame, which holds the whole position.
;
; The work of an open is the idle routine's, one call for each phase that PVW_PHASE names. PH_READY is 0. Each
; status and where it leads (a notice replaces this screen by the notice; the error notice carries the status as
; its parameter byte):
;   PH_FM     fm_drop: 0 to PH_WALK0, 1 (fm is closed) to PH_OPEN, else the error notice
;   PH_OPEN   fm_open: 0 to PH_WALK0, else the error notice
;   PH_WALK0  proof_tc, then pw_shape at PVW_WALK_BUDGET: a reader status from proof_tc is the error notice and no `|-`
;             is the syntax notice; pw_shape answers 0 (the nodes of the proof go to PVW_TOTAL, to PH_FIND), 45 (to
;             PH_WALK), or a refusal; PH_WALK is the same with pw_more
;   refusals  9 the axiom notice, 42 the syntax notice, 38 39 40 43 44 49 50 51 the too large notice, 32 to 37 and
;             41 the does not verify notice, every other status the error notice (screen_proof_idle.inc's table)
;   PH_FIND   pw_find at the frame's place: 0 copies the node's goal number, what it applies, the subgoal count,
;             the subgoals' numbers and places, the parent's place and the node's index; with Lefts asked it takes
;             one and, when there is a parent, goes up to it and to PH_FM, else (the root) clears them and goes on to
;             PH_DROP; else PH_DROP; any other status is the error notice
;   PH_DROP   fm_drop: 0 to PH_BUILD, else the error notice
;   PH_BUILD  one call is one pw_goal slice at PVW_GOAL_BUDGET (PVW_ST_MORE, 45, stays in PH_BUILD), with the fm_put of
;             a finished goal in the same call; statement 0 is the goal, statement k the subgoal k - 1. pw_goal 0
;                           then fm_put: 0 stores
;             it, 10 (PVW_FM_LIMIT) is the limit; pw_goal 52 (PVW_ST_BIG) or 53 (PVW_ST_FULL) is also the limit. At the
;             limit on the goal the goal is no statement of the store (PVW_INSTORE 0) and the build goes on with the
;             subgoals; at the limit on a subgoal that subgoal and every later one are not built; after the last,
;             PH_NODES. Any other status is the error notice
;   PH_NODES  fm_select and fm_nodes for each statement of the store in turn (an idle call each): 0 goes on, 10
;             (PVW_FM_LIMIT) trims the store with fm_trim to the statements before it and goes to PH_FIT, else the
;                           error
;             notice; PH_FIT when all are done
;   PH_FIT    fm_fit_each (the goal at PVW_WIDTH in 3 rows, or in 255 when unfolded, each subgoal in the room its
;                 number
;             leaves, one line; one line for every statement when the goal is not in the store), nothing when the
;                           store
;             is empty, then the view is settled and the call answers a redraw; PH_READY follows
; The statements are in fm's store in the order they were put: the goal first when PVW_INSTORE is 1, then the
; subgoals the caps take, PVW_TAKEN of them, the first PVW_TAKEN subgoals. Subgoal j (from 0) is the store's statement
; j + PVW_INSTORE, which fm_select takes as FFh for statement 0 and the statement less 1 otherwise (proof_fm_index):
;   with
; the goal in the store the goal is FFh and subgoal j is j; with the goal past a cap subgoal 0 is FFh and subgoal j
; is j - 1. A subgoal j from PVW_TAKEN on, and the goal when PVW_INSTORE is 0, are drawn as an ellipsis row.
; The display rows: the goal's PVW_G rows (1 for an ellipsis), the by row, then one for each subgoal, PVW_VROWS in all.
;
; The pending frame and the busy mark. The OS counters lose ticks while interrupts are off, so the screen has no
; clock: PVW_COST is an estimate of the T-states an open or an F1 refit has cost, in units of PVW_UNIT (256), made of
; the pinned mean cost of each idle call (PVW_C_*, from every open of ring's three stages on the reference OS), 10
; units a token for fm_nodes and 24 for fm_fit_each from the tokens the build saw (a line fitted to the figures
; proof_view_rom prints: 4,117 T-states a token, rmse 83,000, and an allowance that leaves 47 of 20,000 views under by
; over 200,000). A key that starts an open (Why on the theorem screen, ENTER, RIGHT, LEFT, F2) leaves the old picture
; up and starts the account at 0: the draw that follows a push, and a key that starts an open answers no redraw, so
; the frame buffer keeps what it held while PVW_PHASE is not 0 and bit 2 of PVW_FLAGS is clear. Before each call the
; idle routine adds that call's estimate. When PVW_COST passes PVW_SLOW_LINE (2,344 units, 600,064 T-states, 100 ms
; at 6 MHz) it draws the pending frame instead of running the call, once: the title with the theorem's label and
; mark, an empty body and the soft keys, as a whole draw; it sets bit 2 and adds PVW_START, the pending frame's own
; cost, to the account as it was before the call, and the call runs at the next idle call. With the pending frame
; drawn, when PVW_COST passes PVW_BUSY_LINE (4,688 units, 200 ms) it draws the mark instead and runs the call at the
; next idle call: the title's right text becomes the mark, a space and the ellipsis, drawn as an idle frame that sends
; row 0 only, once per open (bit 1 of PVW_FLAGS). Both lines use the one estimate, decided before the call, so a
; frame shows up to one call early; an open that ends under the slow line goes from the old picture to the settled
; frame. The pending frame is drawn at once, with bit 2 set and the account at PVW_START, when the old picture cannot
; be trusted: a pop back to this screen, the return from an eviction and a refresh after a power down (proof_enter).
; F1's refit never shows a pending frame and shows the mark over the old picture. The settled frame draws the title
; whole. The screen never reads the speed: at 15 MHz the same T-states take 2.5 times less time, so both frames show
; early, which errs the way it should. A power down cannot fall between a key and the first idle call: the OS
; overwrites the screen only inside the key wait, which the shell enters when no idle work is pending; a refresh
; that did come would run proof_enter with the staging tag cleared and draw the pending frame at once.
;
; What an open costs. At 6 MHz on the reference OS, over the 1,043 opens of every 37th theorem of ring, key to the end of
; the settled blit: median 929,736 T-states, 200 of the 1,043 over 1,800,000, 441 with no pending frame
; (proof_cost_rom.rs prints and pins it). Medians by part: the pending frame, drawn by 602 of the opens, 118,386 (draw
; 44,599, blit 73,787), PH_FM 8,074 (fm was open at every open, no PH_OPEN ran), the walk 171,841 in 6.8 calls (the scan
; for `|-` is 16,547 of the first, the CRC read and compare, since the id itself is kept), PH_FIND 11,153, PH_DROP 8,277,
; PH_BUILD 162,934 in 9.5 calls at PVW_GOAL_BUDGET 4 (mean call 30,502, which PVW_C_BUILD is), PH_NODES 95,374, PH_FIT
; 66,680, the settled frame 216,169 (draw 142,382, blit 73,787). The same views called from a test, which have none of the
; screen's frames and no slices, cost a median of 575,518. What is more is the price of the design: the settled frame and
; its blit less the formulas' own drawing, and the slicing, a call's fixed cost being about 6,000 T-states.
; PVW_GOAL_BUDGET and PVW_WALK_BUDGET are what a slice may keep interrupts off for, not what an open may cost.
;
; Waiting behind a call. A key is looked at between calls. The walk and the goal build run in slices (PVW_WALK_BUDGET
; 24 steps, PVW_GOAL_BUDGET 4; a build call keeps interrupts off for at most 121,429 T-states, 20 ms at 6 MHz, the
; worst of every goal of ring on the reference OS: a continue of rngabl 4, and 61,811 for the dearest first call,
; lttri3 1, pinned in pw_goal_rom.rs; the walk's, pw.z80's header), but
; fm_nodes (358,365 T-states at the most on ring, fm.z80), a cold fm_open (484,449) and fm_fit_each (3,157,826 on
;   ring,
; 526 ms at 6 MHz) run whole, and a key waits behind whichever is running. The pop that goes back to the theorem
; screen runs its enter, which opens the theorem again: ring's median 296,770 and at most 1,784,609 T-states
; (screen_theorem.inc), and a cold fm_open of up to 484,449 more when the walk was cut before PH_DROP, since fm then
; holds the walk's mark and not its own open.
;
; Interrupts: the shell calls the enter, the key, the draw and the idle routine with interrupts on and each returns
;   with
; them on and the speed as it was; inside, every far call is a session that holds them off for its length and gives
; them back. On the stub OS the longest stretch with interrupts off is 14,636 T-states in a walk slice, 41,784 in the
; first walk call (the scan for `|-` and pw_shape) and 37,242 in a build slice (proof_depth.rs).
; Stack, in bytes below the caller's, the return address counted, with interrupts off and on the stub OS: the enter 2;
; the key 2 for CLEAR, 8 for F3 on a settled view (the call to the push, the call that makes the frame, its push),
;   4 for
; every other key; the draw 28, and 4 when it leaves the frame alone for an open that has not shown its pending frame; the idle call at most 8 in PH_FM, PH_OPEN, PH_DROP, PH_NODES, PH_FIT, 16 in
;   PH_WALK0, 12 in
; PH_WALK, PH_FIND and PH_BUILD, 14 when a notice replaces the screen, from the return address down. An interrupt
;   adds its own two bytes.
;
; APP_TEXT is every screen's, and the enter of each screen starts it afresh. The proof screen's variables:
;   PVW_PHASE       the phase. Written by the enter, the idle routine and the keys
;   PVW_FLAGS       bit 0 set while a goal build is under way (pw_goal_more is next); bit 1 set once the busy mark is shown;
;                  bit 2 set once the pending frame is drawn, or at once for an open that never shows it (an F1 refit). The
;                  enter, PH_DROP, PH_BUILD, PH_READY, the idle routine and the keys that start an open
;   PVW_COST        the busy account, in units of PVW_UNIT (256) T-states: see The busy mark. The enter, the keys that open a
;                  view or refit it, and every idle call until the mark is shown write it
;   PVW_NOTES       the notes a move leaves for its partial draw, 2 bytes: the screen row the old highlight was on (0 when
;                  the cursor was on the goal) and how the scroll changed (0 not, 1 by one row down the view, 2 by one row
;                  up). The key writes them, the draw reads them
;   PVW_I           the statement the goal build or the node tables are at. PH_DROP, PH_BUILD, PH_NODES
;   PVW_G PVW_N      the goal's rows (PH_FIT, the settling) and the subgoals (PH_FIND)
;   PVW_STORED PVW_INSTORE PVW_TAKEN  the statements in fm's store, whether the goal is one, the subgoals the store
;                 holds.
;                  PH_DROP, PH_BUILD, PH_NODES write them
;   PVW_GOAL PVW_BY  the node's goal number and what it applies (8000h and more is the theorem's own hypothesis).
;                 PH_FIND
;   PVW_INDENT      the pixels a subgoal's number takes, "N." and 2, all rows alike. PH_FIND
;   PVW_VROWS       the display rows of the view, PVW_G + 1 + PVW_N. The settling
;   PVW_TOTAL       the nodes of the whole proof tree, 3 bytes, for the title. PH_WALK0 and PH_WALK
;   PVW_FRAME       the frame the idle routine and the draw were given. Written by both, read by the phases that
;                 touch the frame and by the notices
;   PVW_OLD         the selected subgoal, on goal, and first row, 4 bytes, which the key keeps to see whether it moved
;                  anything and the draw copies from the frame. The key and the draw
;   PVW_TABLE       1 when the status table is this library's. The draw
;   PVW_TEMP PVW_ROWA  a loop counter and a screen row. The draw, and PVW_TEMP the scan for `|-`
;   PVW_RIGHT       the title's right text and the by row's. The draw
;   PVW_PLACES      the places of the subgoals, less 1, 3 bytes each. PH_FIND; the key reads it
;   PVW_SUBS        the subgoals' goal numbers. PH_FIND
; The frame's bytes the screen writes: PH_FIND bytes 11 to 14 (and 8 for the Lefts), the settling 7 to 10 and 8,
; the key as its header says; nothing else writes them but the shell (scr_make, the push and pop).
; PVW_TCCRC, PVW_TCOK and PVW_TC are in SCR_VARS after the check job's (screen_proof_ram.inc): proof_tc alone writes
;   them.
;
PVW_WALK_BUDGET	.equ 24
PVW_GOAL_BUDGET	.equ 4
PVW_ST_MORE	.equ 45
PVW_ST_BIG	.equ 52
PVW_ST_FULL	.equ 53
PVW_FM_LIMIT	.equ 10
PVW_WIDTH	.equ 92
PVW_GUTTER	.equ 3
PVW_TEXT		.equ 94
PVW_WINDOW		.equ 6
PVW_MODE		.equ 0Ch
PVW_FOLD		.equ 2
PVW_UNIT		.equ 256
PVW_SLOW_LINE	.equ 2344
PVW_BUSY_LINE		.equ 4688
PVW_START	.equ 410
PVW_C_FM		.equ 31
PVW_C_OPEN	.equ 1893
PVW_C_WALK0	.equ 258
PVW_C_WALK	.equ 157
PVW_C_FIND	.equ 48
PVW_C_DROP	.equ 32
PVW_C_BUILD	.equ 121

PH_READY	.equ 0
PH_FM		.equ 1
PH_OPEN		.equ 2
PH_WALK0	.equ 3
PH_WALK		.equ 4
PH_FIND		.equ 5
PH_DROP		.equ 6
PH_BUILD	.equ 7
PH_NODES	.equ 8
PH_FIT		.equ 9

PVW_PHASE	.equ APP_TEXT
PVW_FLAGS	.equ APP_TEXT + 1
PVW_COST		.equ APP_TEXT + 2
PVW_I		.equ APP_TEXT + 4
PVW_G		.equ APP_TEXT + 5
PVW_N		.equ APP_TEXT + 6
PVW_STORED	.equ APP_TEXT + 7
PVW_INSTORE	.equ APP_TEXT + 8
PVW_TAKEN	.equ APP_TEXT + 9
PVW_GOAL		.equ APP_TEXT + 10
PVW_BY		.equ APP_TEXT + 11
PVW_INDENT	.equ APP_TEXT + 13
PVW_VROWS		.equ APP_TEXT + 14
PVW_NOTES	.equ APP_TEXT + 16
PVW_TOTAL	.equ APP_TEXT + 18
PVW_FRAME	.equ APP_TEXT + 21
PVW_OLD		.equ APP_TEXT + 23
PVW_TABLE	.equ APP_TEXT + 27
PVW_TEMP		.equ APP_TEXT + 28
PVW_ROWA		.equ APP_TEXT + 29
PVW_RIGHT	.equ APP_TEXT + 30
PVW_PLACES	.equ PVW_RIGHT + 16
PVW_SUBS		.equ PVW_PLACES + 93
PVW_VARS_END	.equ PVW_SUBS + 31
#if PVW_VARS_END > (APP_TEXT + APP_TEXT_SIZE)
 .error "the proof screen's variables are longer than APP_TEXT"
#endif

#ifdef LIBRARY
; In: HL = the frame. Out: A = 0. Starts an open from the frame: every way into this screen is this enter. The
; picture on the screen is this screen's or the theorem screen's own when the frame's mode is 0 (a push from Why, or
; an ENTER or LEFT whose key answered no redraw) and the staging tag is not 0 (the tag is cleared before a power
; down's refresh): then the account is 0 and the pending frame is not drawn until the open is slow. In every other
; case (a pop back, an eviction's return, a refresh) the pending frame is drawn at once: bit 2 of PVW_FLAGS is
; set and PVW_COST is PVW_START.
proof_enter:
	ld a, PH_FM
	ld (PVW_PHASE), a
	ld de, 8
	add hl, de
	ld a, (hl)
	and PVW_MODE
	ld hl, (APP_STAGE_TAG)
	jr nz, pen_late
	ld a, h
	or l
	jr z, pen_late
	ld hl, 0
	xor a
	jr pen_set
pen_late:
	ld hl, PVW_START
	ld a, 4
pen_set:
	ld (PVW_FLAGS), a
	ld (PVW_COST), hl
	xor a
	ret
#else
proof_enter:
proof_draw:
proof_key:
	xor a
	ret
proof_idle:
	xor a
	ret
#endif

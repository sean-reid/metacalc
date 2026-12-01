; Kind 10, the proof screen as Proof in crates/mcui/src/screens/proof.rs draws it: one node of a theorem's proof,
; the goal, "by <label>" with the mark of what was applied, and the numbered subgoals. ENTER and RIGHT go into the
; highlighted subgoal, LEFT and F2 go up, F1 folds or unfolds the goal, F3 opens the theorem the by row names,
; UP and DOWN move through the goal's rows, the by row and the subgoals, CLEAR pops. The Why key of the theorem
; screen pushes it. screen_proof_idle.inc has the work that builds a node, screen_proof_key.inc the keys and
; screen_proof_draw.inc the draw.
;
; Frame: see screens.inc. The place is pw_find's, in reading order from 1, kept less 1 so that the frame the
; theorem screen pushes (stage and assertion, the rest 0) is the root. Bytes 11 to 13 are the parent's place from 1,
; 0 for the root and FFFFFFh while the find of this node has not run. The mode in bits 2 and 3 of byte 8 says how
; the idle routine settles the view the frame names: 0 for a node ENTER went into, 1 for one the frame holds
; settled (a pop back to this screen, a refresh after a power down), 2 for one LEFT went up to, 3 for one F1 refits.
;
; The work of an open is the idle routine's, in phases that PS_PHASE names and each idle call runs one of:
;   PH_FM     fm_drop: 0 to PH_WALK0, 1 (fm closed) to PH_OPEN, else the error notice
;   PH_OPEN   fm_open: 0 to PH_WALK0, else the error notice
;   PH_WALK0  the id of `|-` (none: the syntax notice), then pw_shape at PS_WALK_BUDGET; PH_WALK is the same with pw_more
;   PH_WALK   45 stays in PH_WALK; 0 keeps the total and goes to PH_FIND; the refusals are notices (pi_refusals)
;   PH_FIND   pw_find at the frame's place: 0 copies the node's goal number, what it applies, the subgoal count, the
;             subgoals' numbers and places, the parent and the index, then acts on the Lefts asked, else PH_DROP
;   PH_DROP   fm_drop: 0 to PH_BUILD, else the error notice
;   PH_BUILD  pw_goal for the goal and then each subgoal, pw_goal_more while it answers 45, at PS_GOAL_BUDGET, and
;             fm_put at once when it answers 0. fm_put 10, pw_goal 52 or 53: that statement and every later subgoal
;             are ellipsis rows, and a goal that is refused is no row of the store
;   PH_NODES  fm_select and fm_nodes for each statement of the store in turn; 10 trims the store at that statement
;   PH_FIT    fm_fit_each (3 rows for the goal, 255 when unfolded, one line for every statement when the goal is not
;             in the store), then the view is settled and the idle routine answers a redraw
; PH_READY is 0. The statements are in fm's store in the order they were put: the goal first when PS_INSTORE is 1,
; then the subgoals the caps take, PS_TAKEN of them. A row k of the view is store statement k + PS_INSTORE.
;
; APP_TEXT, rebuilt by every enter and by the idle routine from the frame (a notice above this screen and an auto
; power down lose it):
;   PS_PHASE PS_FLAGS PS_COST PS_NOTES  the phase, bit 0 of the flags (a goal build under way), and the bytes kept
;                  for the partial draws and the busy mark
;   PS_I           the statement the build or the node tables are at
;   PS_G PS_N PS_STORED PS_INSTORE PS_TAKEN  the goal's rows, the subgoals, the statements in fm's store, whether
;                  the goal is one of them, the subgoals the store holds
;   PS_GOAL PS_BY  the node's goal number and what it applies (8000h and more is the theorem's own hypothesis)
;   PS_INDENT      the pixels a subgoal's number takes, "N." and 2, all rows alike
;   PS_VROWS        the display rows of the view, PS_G + 1 + PS_N
;   PS_TOTAL       the nodes of the whole proof tree, 3 bytes, for the title
;   PS_FRAME       the frame the idle routine and the draw were given
;   PS_OLD         the selected subgoal, on goal and first row, which the key keeps to see whether it moved anything
;                  and the draw copies from the frame
;   PS_TABLE       1 when the status table is this library's: the draw sets it
;   PS_TEMP PS_ROWA  a loop counter and a screen row
;   PS_RIGHT       the title's right text and the by row's
;   PS_PLACES      the places of the subgoals, less 1, 3 bytes each
;   PS_SUBS        the subgoals' goal numbers

PS_WALK_BUDGET	.equ 24
PS_GOAL_BUDGET	.equ 1
PS_ST_MORE	.equ 45
PS_ST_BIG	.equ 52
PS_ST_FULL	.equ 53
PS_FM_LIMIT	.equ 10
PS_WIDTH	.equ 92
PS_GUTTER	.equ 3
PS_TEXT		.equ 94
PS_WINDOW		.equ 6
PS_MODE		.equ 0Ch
PS_FOLD		.equ 2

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

PS_PHASE	.equ APP_TEXT
PS_FLAGS	.equ APP_TEXT + 1
PS_COST		.equ APP_TEXT + 2
PS_I		.equ APP_TEXT + 4
PS_G		.equ APP_TEXT + 5
PS_N		.equ APP_TEXT + 6
PS_STORED	.equ APP_TEXT + 7
PS_INSTORE	.equ APP_TEXT + 8
PS_TAKEN	.equ APP_TEXT + 9
PS_GOAL		.equ APP_TEXT + 10
PS_BY		.equ APP_TEXT + 11
PS_INDENT	.equ APP_TEXT + 13
PS_VROWS		.equ APP_TEXT + 14
PS_NOTES	.equ APP_TEXT + 16
PS_TOTAL	.equ APP_TEXT + 18
PS_FRAME	.equ APP_TEXT + 21
PS_OLD		.equ APP_TEXT + 23
PS_TABLE	.equ APP_TEXT + 27
PS_TEMP		.equ APP_TEXT + 28
PS_ROWA		.equ APP_TEXT + 29
PS_RIGHT	.equ APP_TEXT + 30
PS_PLACES	.equ PS_RIGHT + 16
PS_SUBS		.equ PS_PLACES + 93
PS_VARS_END	.equ PS_SUBS + 31
#if PS_VARS_END > (APP_TEXT + APP_TEXT_SIZE)
 .error "the proof screen's variables are longer than APP_TEXT"
#endif

#ifdef LIBRARY
; In: HL = the frame. Out: A = 0. Starts an open from the frame: every way into this screen is this enter.
proof_enter:
	ld a, PH_FM
	ld (PS_PHASE), a
	xor a
	ld (PS_FLAGS), a
	ld (PS_COST), a
	ld (PS_COST + 1), a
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

; The screen kinds the shell gives the screen stack (scr/scr.z80), the kind table and the routines
; that build a frame to push. The kind table has a row of five addresses, enter, draw, key, land and
; idle, for each kind. Kind 1 is in screen_libraries.inc, kind 2 in screen_notice.inc, kind 3 in
; screen_about.inc, kind 4 in screen_stage.inc, kind 5, checking, in screen_checking.inc, kind 6, the
; theorem list, in screen_list.inc, kind 7, the theorem, in screen_theorem.inc, kind 8, the sections of a
; stage, in screen_sections.inc, kind 9, the theorem's distinct-variable conditions, in screen_dist.inc, kind 10, a node
; of a theorem's proof, in screen_proof.inc, kind 11, the proving screen Try opens, in screen_try.inc on the Try
; page, and kind 12, My proofs, in screen_myproofs.inc on the Try page, which only a build with a library has. Only kind 6 has a land, list_land in screen_list_land.inc, and every other row's land is screen_ret. Kinds 5, 6,
; 10 and 11 have an idle routine, checking_idle, list_idle, proof_idle and try_idle_far; the idle of the others is
; screen_idle.
;
; Frames, 16 bytes: byte 0 the kind, the rest 0 but what the kind keeps there.
;   KIND_LIBRARIES  byte 1 the cursor, byte 2 the first row shown
;   KIND_NOTICE     byte 1 the notice's number, byte 2 its one parameter byte
;   KIND_ABOUT      none
;   KIND_STAGE      byte 1 the stage
;   KIND_CHECKING   byte 1 the stage, byte 2 1 once its check has finished
;   KIND_LIST       byte 1 the stage, bytes 2 and 3 the cursor's assertion, 4 and 5 the first shown,
;                   byte 6 the kind of assertion shown,
;                   byte 7 the find's length and miss bit, bytes 8 to 15 its characters
;   KIND_THEOREM    byte 1 the stage, bytes 2 and 3 the assertion, 4 the cursor's statement, 5 its node,
;                   6 and 7 the first row shown, 8 following, 9 1 once entered
;   KIND_SECTIONS   byte 1 the stage, bytes 2 and 3 the cursor's title, 4 and 5 the first title shown
;   KIND_DIST       byte 1 the stage, bytes 2 and 3 the assertion, 4 and 5 the first row shown
;   KIND_PROOF      byte 1 the stage, bytes 2 and 3 the assertion, bytes 4 to 6 the node's place in reading
;                   order less 1, 7 the selected subgoal, 8 flags (bit 0 on the goal, bit 1 unfolded, bits 2
;                   and 3 how the view is rebuilt, the high four bits the Lefts asked before the find), 9 and
;                   10 the first display row shown, 11 to 13 the parent's place from 1 (0 none; ENTER and RIGHT
;                   write the node they leave, LEFT and F2 write FFFFFFh, not known until the find has run),
;                   14 the node's index among its parent's subgoals, 15 the subgoal a Left came from
;   KIND_TRY        byte 1 the stage, bytes 2 and 3 the assertion, 4 0 to 4 as screen_try.inc gives them, 5 the goal on screen
;                   (FFh for none), 6 the view (0 Candidates, 1 Hyps, 2 Tree), 7 the hypothesis under the cursor, 8 the
;                   first one shown, 9 the rows the goal takes, which the Candidates and Hyps views' full draw writes, 10 and 11 the log's length
;                   before the open (a Tree frame: 10 the rows still to draw, 11 1 while the key row shows Go), 12 the
;                   candidate under the cursor, 13 the first shown, 14 the Tree view's cursor row, 15 its first row shown
;   KIND_MYPROOFS   byte 1 the cursor, byte 2 the first row shown, bytes 3 and 4 the number of the variable under the cursor,
;                   byte 5 the mode (bit 7 set when bytes 3 and 4 hold a number, bit 0 set in the delete question), bytes 6 and 7
;                   the length and 8 and 9 the sum word of the variable the question is about, byte 10 the rows still to draw when
;                   the rows come in parts
;
; The routines run on this page, and so do their constant strings, which the canvas cannot read: a
; draw copies its screen's block (strings.inc) to APP_STAGE with app_stage_block and hands the canvas
; the copy's addresses, or the address of a string it built in APP_TEXT.

KIND_LIBRARIES	.equ 1
KIND_NOTICE	.equ 2
KIND_ABOUT	.equ 3
KIND_STAGE	.equ 4
KIND_CHECKING	.equ 5
KIND_LIST	.equ 6
KIND_THEOREM	.equ 7
KIND_SECTIONS	.equ 8
KIND_DIST	.equ 9
KIND_PROOF	.equ 10
KIND_TRY	.equ 11
KIND_MYPROOFS	.equ 12
FRAME_CURSOR	.equ 1
FRAME_TOP	.equ 2

screen_kinds:
	.dw libs_enter, libs_draw, libs_key, screen_ret, screen_idle
	.dw notice_enter, notice_draw, notice_key, screen_ret, screen_idle
	.dw about_enter, about_draw, about_key, screen_ret, screen_idle
	.dw stage_enter, stage_draw, about_key, screen_ret, screen_idle
	.dw checking_enter, checking_draw, checking_key, screen_ret, checking_idle
	.dw list_enter, list_draw, list_key, list_land, list_idle
	.dw theorem_enter, theorem_draw, theorem_key, screen_ret, screen_idle
	.dw sections_enter, sections_draw, sections_key, screen_ret, screen_idle
	.dw dist_enter, dist_draw, dist_key, screen_ret, screen_idle
	.dw proof_enter, proof_draw, proof_key, screen_ret, proof_idle
	.dw try_enter_far, try_draw_far, try_key_far, screen_ret, try_idle_far
#ifdef LIBRARY
	.dw myp_enter_far, myp_draw_far, myp_key_far, screen_ret, screen_idle
#else
	.dw screen_ret, screen_ret, screen_ret, screen_ret, screen_idle
#endif

try_enter_far:
	FAR_JUMP_TRY(try_enter)
try_draw_far:
	FAR_JUMP_TRY(try_draw)
try_key_far:
	FAR_JUMP_TRY(try_key)
try_idle_far:
	FAR_JUMP_TRY(try_idle)
#ifdef LIBRARY
myp_enter_far:
	FAR_JUMP_TRY(myp_enter)
myp_draw_far:
	FAR_JUMP_TRY(myp_draw)
myp_key_far:
	FAR_JUMP_TRY(myp_key)
#endif

screen_first:
	.db KIND_LIBRARIES
	.fill 15, 0

screen_ret:
	ret

; Out: A = SCR_STAY, carry clear: nothing pending.
screen_idle:
	xor a
	ret

; In: HL = a frame, A = kind, B = number, C = parameter. Writes them and zeros the rest.
; Out: HL = the frame. Destroys AF BC DE.
screen_make:
	push hl
	ld (hl), a
	inc hl
	ld (hl), b
	inc hl
	ld (hl), c
	inc hl
	ld d, h
	ld e, l
	inc de
	ld (hl), 0
	ld bc, SCR_FRAME - 4
	ldir
	pop hl
	ret

; In: A = the kind, B = the number. Fills scr_new with that frame for a key routine to push.
; Out: A = SCR_PUSH.
screen_push:
	ld c, 0

; In: A = the kind, B = the number, C = the parameter. As screen_push.
screen_push_param:
	ld hl, scr_new
	call screen_make
	ld a, SCR_PUSH
	ret

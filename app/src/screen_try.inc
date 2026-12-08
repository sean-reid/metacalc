; Kind 10, the proving screen as Proving in crates/mcui/src/screens/proving.rs draws it with the search on, the candidates in the
; section's order and the finish on: the goal in up to two rows, "hyps: N" under it, the candidate list (screen_try_list.inc) with
; its cursor and the keys Aply, Hyp, Undo and Tree, and the Tree view (screen_try_tree.inc). A step or a replay that leaves no goal open runs the finish
; (screen_try_finish.inc).
; The Try key of the theorem screen pushes it. The routines run on the Try page beside the session's
; AppVars (try_session.inc); the entry page has a stub for each (screens.inc). The screen calls the engine (eg/), which is on
; the kernel page, through a stub of far_eg.inc for each entry, which goes to the wrapper of eg_wrappers.inc that loads IX
; from TY_BASE: every call site holds TY_BASE current and loads no IX of its own. A call destroys IX. Built: the open of a theorem with no
; saved proof and of one with a saved proof, which replays in idle slices behind a pending frame
; (screen_try_replay.inc), the Candidates view's frame with its list found in idle slices (screen_try_scan.inc) and its
; cursor, Aply (screen_try_apply.inc), the Hyps view (screen_try_hyps.inc), the Tree view with Go, the keys that push a notice
; and CLEAR, Use and Undo (screen_try_step.inc), and the refusal of a saved proof that uses a theorem marked failed.
;
; Frame: byte 1 the stage, bytes 2 and 3 the assertion, as the theorem screen pushes it with theorem_push_kind;
; byte 4 is 0 before the enter, 1 once the session is open and settled, 2 while a saved proof or an Undo replays, 3 while
; it replays with the busy mark up, 4 for a notice this screen draws itself, byte 5 then its text, and 5 while the finish
; goes on in idle slices behind the busy mark; byte 5 the goal on screen, FFh for none (a saved proof's FEh, the finished mark, opens as FFh); byte 6 the view, 0
; Candidates, 1 Hyps or 2 Tree; byte 7 the hypothesis under the cursor and byte 8 the first one shown; byte 9 the rows the
; goal takes, which the full draw of the Candidates and Hyps views writes and the cursor's page reads; bytes 10 and 11 the log's
; length before the open grew it, which the replay's failure cuts it back to (written by te_saved, 0 in a fresh frame), and in a
; settled Tree frame byte 10 the rows of the window still to draw and byte 11 1 while the key row shows Go, else 0;
; byte 12 the candidate under the cursor and byte 13 the first candidate shown, 0 at every landing; byte 14 the row under the
; Tree view's cursor and byte 15 the first row it shows. Position only: the derived state is the engine's,
; kept in MCWORK, and every draw and key finds MCWORK and the log again with ts_find and uses the addresses at once.
;
; Enter, for a frame whose byte 4 is 0, in the model's order: an axiom, a statement past the caps (the theorem
; screen's TV_LARGE, which it left in APP_TEXT and nothing has written since), a conclusion whose first symbol is
; not "|-", then ts_open and eg_start, eg_log_start and eg_following. Each refusal writes a notice frame
; (KIND_NOTICE, NOTICE_TRY and the text's number) over the screen's own and answers 0, so the notice is on top of the
; theorem: the axiom, "its statement is too large" (also for EG_CAP_HEAP), "it proves a syntax statement" (every
; other status of eg_start), "Not enough memory" for TS_NO_RAM and "the saved proof is damaged" for a log that is
; there, which ts_close closes again. A session that was opened is closed again by every refusal after ts_open.
; A fresh Try shows no pending frame however long it takes: the frame before the key stays until the goal is drawn,
; 359 ms at 6 MHz from the key to the end of the blit, ismnd's, the slowest of ring's theorems on the reference OS.
; A saved proof is scanned once eg_open has accepted the log and the theorem is the frame's, before the first slice: ty_failed
; (screen_try_replay.inc) asks the status table, one lookup a step, and reads the kind of a record the table holds as failed: a theorem is the
; notice "the saved proof uses a theorem that failed its check", the log as it was, and an axiom refuses nothing. The model refuses on the library's own record
; that the kernel rejected the theorem at export; the calculator knows only what a check marked, so a proof resting on a
; rejected theorem no check has visited opens. The scan costs 7,474 T-states a step and 143 more on the reference OS
; (4,566 and 143 on the stub OS): the open of 96 steps takes 907,338 before its first slice. A step held as failed adds its record's read: 4,547 for ax-1's, 651 for one the reader holds, more with more hypotheses.
; A frame whose byte 4 is not 0 is entered again after a power down or an uncovering: it builds nothing.
; Stack, the stub's return address counted, interrupts off: the enter of a new proof 28 bytes on the stub OS and 42 on the
; reference OS, of a saved proof 32 and 46 whether the scan refuses it or not, F2 or CLEAR in the Hyps view 8, CLEAR 24 and
; 38; an interrupt taken adds the handler's frame, 2 bytes on the stub and at most 10 on the reference OS.
; The deepest point is the OS's lookup under ts_find (or the reader's read of the library on the stub OS, where the enter of a
; saved proof, Undo by replay and a replay slice reach it through the engine's crossing and the reader's). Of the engine
; calls eg_resolve in the Hyps view is the deepest at 28 bytes on both OSes, its crossing's 4 among them; eg_hyp is 20.
; A status a reader call answers and the status of ts_find or eg_log_start are the enter's, which the shell shows as
; the error notice.
;
; Key (screen_try_key.inc): CLEAR in the Hyps and Tree views goes back to Candidates; in the Candidates view it closes the
; session with ts_close and pops, the log cut to its steps and a proof with none leaving no AppVar. F2 switches between
; Candidates and Hyps and does nothing in the Tree view, and the arrows move the
; hypothesis cursor in the Hyps view, the candidate cursor in the Candidates view (within the rows found so far) and the row
; cursor of the Tree view (within its rows), each redrawing only when the cursor moved. An arrow reaches 28 bytes of stack on
; the stub OS and 42 on the reference OS. While
; the frame replays only CLEAR acts. Enter and F1 in the Candidates view are Aply (screen_try_apply.inc), F5 opens the Tree view or leaves it (screen_try_tree.inc); Use and Undo are in screen_try_step.inc; every
; other key stays.
;
; Partial draws: in either view an arrow that moves the cursor stores a value in scr_patch (the kinds are in
; screen_try_part.inc) and the draw changes only the rows that differ: the old and the new cursor's, or the list's. The scan's
; slices store a value too (TYP_TITLE to TYP_TITLE_ROW): the title's row, the candidate list's text, the row a hit adds or the
; title and that row. The key stores the length of the list it moved in, in TY_NHYPS, for it. A slice's patch and a key's never
; reach one draw: scr_key and scr_idle store 0 before the routine runs and the draw and the blit follow each. Any other key, a
; notice, a pop and a wake leave scr_patch 0.
;
; Draw: described in screen_try_draw.inc.
; A goal whose term is past 192 bytes is drawn as the ellipsis row alone and is never scanned (CBD_NEVER), so the list area is blank
; and Aply answers the notice "No candidate"; the Hyps view, Use and Undo work as for any goal.
;
; The scan keeps its state in MCWORK (try_session.inc, screen_try_scan.inc), so the frame has no more of it than the
; cursor and the first row shown. The reset is at every landing and nowhere else: a fresh Try's enter, the end of a replay
; (a saved proof's open, Undo by replay), Use, Aply, Go and Undo by restore, all through tyu_land and te_started.
;
; Variables (try_vars.inc, shared with the builder on the data page). The frame holds the position. What a call works on
; lies in four places, all in bank B, which the OS overwrites at an auto power down, so nothing here outlives a call but
; the frame: the term in EG_ITEM, the first 192 bytes after EG_BASE of FM_SCRATCH (try_term); R, the 126 bytes of
; APP_STAGE's data (the builder's ids of the unknowns, its axiom's conclusion and shape, then the title's strings); the
; top 238 bytes of APP_BUF, the room of APP_TEXT (the tokens from the bottom, the work stack from the top, and after
; fm_put the constant strings of the draw); and the 32 bytes at TY_VARS, the end of the 101 bytes ram_map.inc left
; unassigned, TRY_VARS. A draw clears the tag of APP_STAGE, since R lies over the staged strings, and stages nothing of
; the entry page. The other 69 bytes of the unassigned 101, from APP_SENTINEL less 101, are left free for the tests' call
; driver (crates/mcemu/tests/try_session/rig.rs).
;
; The reset of the candidate scan borrows APP_BUF + 72 to +200 (TS_ATAB, screen_try_scan.inc) from the copy of the engine's
; arities to the return of lib_pack. Every reset ends in a full draw (tyu_land answers SCR_REDRAW, te_started returns to a push)
; and the builder's tokens and work stack, the draw's strings and a key's or slice's patch are built inside the draw or the patch
; that uses them, so none of them is live then; the lib_scan staging in APP_BUF + 0 to +72 is copied again by every slice.

TYF_OPEN	.equ 4
TYF_GOAL	.equ 5
TYF_VIEW	.equ 6
TYF_AT		.equ 7
TYF_TOP		.equ 8
TYF_ROWS	.equ 9
TYF_LEN		.equ 10
TYF_CUR		.equ 12
TYF_FIRST	.equ 13
TYF_TAT		.equ 14
TYF_TTOP	.equ 15
TYF_SHOWN	.equ 11
TYF_BITS	.equ 10
TYF_TREE	.equ 2
TYF_READY	.equ 1
TYF_REPLAY	.equ 2
TYF_MARK	.equ 3
TYF_NOTICE	.equ 4
TYF_FINISH	.equ 5
TY_KEPT		.equ 16

#include "try_vars.inc"

TYT_AXIOM	.equ 0
TYT_LARGE	.equ 1
TYT_SYNTAX	.equ 2
TYT_MEMORY	.equ 3
TYT_DAMAGED	.equ 4
TYT_NOROW	.equ 5
TYT_UNDO	.equ 6
TYT_NOMATCH	.equ 7
TYT_DISTINCT	.equ 8
TYT_BIG		.equ 9
TYT_REFUSED	.equ 10
TYT_LIBRARY	.equ 11
TYT_FULL	.equ 12
TYT_OTHER	.equ 13
TYT_FAILED	.equ 14
TYT_APPLY_SHIFT	.equ 8
TYT_NOMATCH_A	.equ TYT_NOMATCH + TYT_APPLY_SHIFT
TYT_DISTINCT_A	.equ TYT_DISTINCT + TYT_APPLY_SHIFT
TYT_BIG_A	.equ TYT_BIG + TYT_APPLY_SHIFT
TYT_REFUSED_A	.equ TYT_REFUSED + TYT_APPLY_SHIFT
TYT_UNKNOWN	.equ 19
TYT_UNCHECKED	.equ 20
TYT_BARRED	.equ 21

#ifdef LIBRARY
tyf_ui_clear:
	FAR_JUMP_DRAW(ui_clear)
tyf_ui_title:
	FAR_JUMP_DRAW(ui_title)
tyf_ui_text:
	FAR_JUMP_DRAW(ui_text)
tyf_ui_text_centered:
	FAR_JUMP_DRAW(ui_text_centered)
tyf_ui_soft_keys:
	FAR_JUMP_DRAW(ui_soft_keys)
tyf_ui_text_width:
	FAR_JUMP_DRAW(ui_text_width)
tyf_ui_invert_row:
	FAR_JUMP_DRAW(ui_invert_row)
tyf_ui_truncate:
	FAR_JUMP_DRAW(ui_truncate)
tyf_ui_clear_rows:
	FAR_JUMP_DRAW(ui_clear_rows)
tyf_ui_shift_rows:
	FAR_JUMP_DRAW(ui_shift_rows)
tyf_fm_open:
	FAR_JUMP_DRAW(fm_open)
tyf_fm_drop:
	FAR_JUMP_DRAW(fm_drop)
tyf_fm_trim:
	FAR_JUMP_DRAW(fm_trim)
tyf_fm_put:
	FAR_JUMP_DRAW(fm_put)
tyf_fm_fit:
	FAR_JUMP_DRAW(fm_fit)
tyf_fm_clip:
	FAR_JUMP_DRAW(fm_clip)
tyf_fm_draw:
	FAR_JUMP_DRAW(fm_draw)
tyf_fm_statement:
	FAR_JUMP_DRAW(fm_statement)
tyf_lib_conclusion:
	FAR_JUMP_DATA(lib_conclusion)
tyf_lib_symbol_name:
	FAR_JUMP_DATA(lib_symbol_name)
tyf_label:
	FAR_JUMP_ENTRY(list_label_text)
tyf_room:
	FAR_JUMP_ENTRY(list_room)
tyf_dec:
	FAR_JUMP_ENTRY(app_dec16)
tyf_push:
	FAR_JUMP_ENTRY(screen_push_param)
tyf_store_get_own:
	FAR_JUMP_ENTRY(store_get_own)
tyf_lib_assertion_count:
	FAR_JUMP_DATA(lib_assertion_count)
tyf_ui_list_row:
	FAR_JUMP_DRAW(ui_list_row)

; In: HL = the frame. Out: A = 0, or a status.
try_enter:
	ld (TY_FRAME), hl
	push hl
	pop ix
	ld a, (ix + TYF_OPEN)
	or a
	jr z, te_fresh
	xor a
	ret
te_fresh:
	ld l, (ix + 2)
	ld h, (ix + 3)
	ld (TY_NUM), hl
	call tyf_lib_record
	or a
	ret nz
	ld a, (lr_dkind)
	or a
	ld a, TYT_AXIOM
	jp z, te_notice
	ld a, (TV_LARGE)
	or a
	ld a, TYT_LARGE
	jp nz, te_notice
	ld hl, (TY_NUM)
	ld de, FM_SCRATCH
	call tyf_lib_conclusion
	or a
	ret nz
	ld a, (FM_SCRATCH)
	ld de, FM_SCRATCH
	call tyf_lib_symbol_name
	or a
	ret nz
	ld a, b
	cp 2
	jr nz, te_syntax
	ld hl, (FM_SCRATCH)
	ld de, '|' | ('-' << 8)
	or a
	sbc hl, de
	jr z, te_open
te_syntax:
	ld a, TYT_SYNTAX
	jp te_notice
te_open:
	ld hl, (TY_NUM)
	call ts_name_log
	call ts_far_find
	jr nc, te_go
	call ts_count
	cp TY_KEPT
	ld a, TYT_FULL
	jp nc, te_tnotice
te_go:
	ld hl, (TY_NUM)
	call ts_open
	or a
	jp z, te_new
	cp TS_SAVED
	jr z, te_saved
	cp TS_NO_RAM
	ld a, TYT_MEMORY
	jp z, te_notice
	ld a, TYT_DAMAGED
	jp te_notice
te_saved:
	ld ix, (TY_FRAME)
	ld (ix + TYF_LEN), c
	ld (ix + TYF_LEN + 1), b
	call ts_find
	jp c, te_lost
	ld (TY_BASE), hl
	ld (TY_LOG), de
	ex de, hl
	ld ix, (TY_FRAME)
	ld c, (ix + TYF_LEN)
	ld b, (ix + TYF_LEN + 1)
	call tyf_eg_open
	or a
	jr z, te_opened
	cp EG_BAD_LOG
	jr nz, te_refused
	ld a, b
	cp EG_LOG_LIBRARY
	ld a, TYT_LIBRARY
	jr z, te_abort
te_damaged:
	ld a, TYT_DAMAGED
	jr te_abort
te_refused:
	cp EG_CAP_HEAP
	ld a, TYT_LARGE
	jr z, te_abort
	jr te_damaged
te_opened:
	ld hl, (TY_LOG)
	ld bc, 9
	add hl, bc
	ld e, (hl)
	inc hl
	ld d, (hl)
	ld hl, (TY_NUM)
	or a
	sbc hl, de
	ld a, TYT_OTHER
	jr nz, te_abort
	call ty_library
	or a
	jp nz, te_lost
	call ty_failed
	ld a, TYT_FAILED
	jr c, te_abort
	ld hl, (TY_LOG)
	ld bc, 11
	add hl, bc
	ld e, (hl)
	ld a, e
	cp $FE
	jr nz, te_goal
	ld e, $FF
te_goal:
	ld ix, (TY_FRAME)
	ld (ix + TYF_GOAL), e
	ld (ix + TYF_OPEN), TYF_REPLAY
	xor a
	ret
te_abort:
	push af
	ld ix, (TY_FRAME)
	ld l, (ix + TYF_LEN)
	ld h, (ix + TYF_LEN + 1)
	call ts_abort
	pop af
	cp TYT_LIBRARY
	jr nc, te_tnotice
	jr te_notice
te_new:
	call ts_find
	jr c, te_lost
	ld (TY_BASE), hl
	ld (TY_LOG), de
	ld hl, (TY_NUM)
	call tyf_eg_start
	or a
	jr z, te_started
	cp EG_CAP_HEAP
	ld a, TYT_LARGE
	jr z, te_closed
	ld a, TYT_SYNTAX
	jr te_closed
te_started:
	ld hl, (TY_LOG)
	call tyf_eg_log_start
	or a
	jr nz, te_lost
	call ty_library
	or a
	jr nz, te_lost
	ld a, $FF
	call tyf_eg_following
	or a
	jr nz, te_lost
	ld a, e
	ld (TY_GOAL), a
	call ty_reset
	ld a, (TY_GOAL)
	ld e, a
	ld hl, (TY_FRAME)
	ld bc, TYF_OPEN
	add hl, bc
	ld (hl), 1
	inc hl
	ld (hl), e
	xor a
	ret
te_lost:
	push af
	call ts_close
	pop af
	ret
te_closed:
	push af
	call ts_close
	pop af

; In: A = the notice text's number, TY_FRAME. Writes the notice frame over the screen's own and builds
; its text. Out: A = 0.
te_notice:
	ld hl, (TY_FRAME)
	ld (hl), KIND_NOTICE
	inc hl
	ld (hl), NOTICE_TRY
	inc hl
	ld (hl), a
	call try_notice_text
	xor a
	ret

; In: A = the notice text's number, TY_FRAME. Makes the frame this screen's own notice, which its draw puts up in up
; to three lines. Out: A = 0. Destroys AF IX.
te_tnotice:
	ld ix, (TY_FRAME)
	ld (ix + TYF_GOAL), a
	ld (ix + TYF_OPEN), TYF_NOTICE
	xor a
	ret

; In: A = a text's number. Builds the notice's title, line and second line from the strings below.
; Out: A = 0. Destroys AF BC DE HL.
try_notice_text:
	push af
	add a, a
	ld e, a
	ld d, 0
	ld hl, try_titles
	add hl, de
	ld e, (hl)
	inc hl
	ld d, (hl)
	ex de, hl
	ld de, NT_TITLE
	call try_copy
	pop af
	ld e, a
	add a, a
	add a, e
	add a, a
	ld e, a
	ld d, 0
	ld hl, try_lines
	add hl, de
	ld e, (hl)
	inc hl
	ld d, (hl)
	inc hl
	push hl
	ex de, hl
	ld de, NT_LINE
	call try_copy
	pop hl
	ld e, (hl)
	inc hl
	ld d, (hl)
	ex de, hl
	ld de, NT_MORE
	call try_copy
	xor a
	ret

; In: HL = a string, DE = where. Copies it and its 0.
try_copy:
	ld a, (hl)
	ld (de), a
	inc hl
	inc de
	or a
	jr nz, try_copy
	ret

try_titles:
	.dw try_prove, try_prove, try_prove, try_prove, try_prove
	.dw try_t_apply, try_t_undo
	.dw try_t_use, try_t_use, try_t_use, try_t_use
	.dw try_prove, try_prove, try_prove, try_prove
	.dw try_t_apply, try_t_apply, try_t_apply, try_t_apply, try_t_apply, try_t_apply, try_t_apply
try_lines:
	.dw try_axiom, tb_blank, tb_blank, try_large1, try_large2, tb_blank, try_syntax1, try_syntax2, tb_blank
	.dw try_memory, tb_blank, tb_blank, try_damaged1, try_damaged2, tb_blank
	.dw try_nocand, tb_blank, tb_blank
	.dw try_nothing, tb_blank, tb_blank, try_nomatch, tb_blank, tb_blank, try_distinct1, try_distinct2, tb_blank
	.dw try_big, tb_blank, tb_blank, try_refused, tb_blank, tb_blank
	.dw try_library1, try_library2, tb_blank, try_full1, try_full2, try_full3, try_other1, try_other2, tb_blank
	.dw try_failed1, try_failed2, try_failed3
	.dw try_nomatch, tb_blank, tb_blank, try_distinct1, try_distinct2, tb_blank, try_big, tb_blank, tb_blank, try_refused, tb_blank, tb_blank
	.dw try_notknown, tb_blank, tb_blank, try_unchecked1, try_unchecked2, tb_blank, try_barred, tb_blank, tb_blank

#include "screen_try_key.inc"
#include "screen_try_step.inc"
#include "screen_try_apply.inc"
#include "screen_try_marks.inc"
#include "screen_try_replay.inc"
#include "screen_try_finish.inc"
#include "screen_try_draw.inc"
#include "screen_try_hyps.inc"
#include "screen_try_scan.inc"
#include "screen_try_part.inc"
#include "screen_try_tree.inc"
#include "screen_try_tree_move.inc"
#include "screen_try_goal.inc"
#include "screen_try_strings.inc"
#else
try_notice_text:
	xor a
	ret
try_enter:
	xor a
	ret
try_draw:
	xor a
	ret
try_key:
	xor a
	ret
try_idle:
	xor a
	ret
#endif

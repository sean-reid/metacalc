; The Try screen's replay (screen_try.inc has the kind's header): the open of a saved proof and Undo with no valid copy
; both leave the engine's session started and the log's steps still to apply, and the frame's byte 4 at TYF_REPLAY.
; Each idle call then looks up the workspace and the log again with ts_find and applies one step with eg_replay, so the
; shell looks for a key between every two steps; the draw of such a frame is the title with the label and an empty body
; (screen_try_draw.inc), so the pending frame comes first and has no mark. The first idle call of a TYF_REPLAY frame
; asks ty_phase: when the estimate of the whole replay passes 200 ms it sets byte 4 to TYF_MARK and answers SCR_REDRAW
; with carry set and scr_patch TYP_TITLE without running a step, which draws row 0 again with an ellipsis after the label,
; once (screen_try_part.inc), the rest of the pending frame as it was. The screen never
; reads the speed: at 15 MHz the same T-states take 2.5 times less time, so the mark shows early. Frame bytes 10 and 11
; hold the log's length as it was before the open grew it, which a replay that fails cuts it back to; 0 for an Undo,
; whose log is cut and kept.
;
; The estimate, in units of 256 T-states: 183 for the start and 3 for each syntax axiom (46,900 + 790 each) and 625 for
; each step (160,000), over TY_BUSY_LINE = 4688 (1,200,000, 200 ms at 6 MHz). It reads the steps from the log's header
; and the syntax axioms from the workspace, which the start has set.
;
; The replay ends when eg_replay answers 0. The goal is then the frame's byte 5, the log header's goal for an open and
; the goal the undone group began on for an Undo, if that goal is open, else eg_following; eg_log_screen writes it to the
; log and the frame is the settled Candidates view of it, as tyu_land leaves it. A log whose step does not replay (the
; open's eg_open does not run the steps) is the notice "the saved proof is damaged", drawn by the screen itself, with the
; workspace deleted and the log cut back to the length in bytes 10 and 11, or closed when they are 0.
;
; The mark decision of try_idle and ty_phase stand in for proof_idle's busy account (screen_proof_idle.inc), whose mark is
; scr_patch 2, a redraw of row 0 by ppt_busy (screen_proof_part.inc); this screen's is the patch TYP_TITLE, and the draw of
; a pending frame with scr_patch not 0 clears row 0 and draws the title again, leaving the keys.
;
; try_idle  In: HL = the frame. Out: SCR_STAY with carry clear when nothing is pending; SCR_STAY with carry set while
;           steps are left; SCR_REDRAW with carry set once, for the mark; SCR_REDRAW with carry clear when the replay
;           ended or failed. For a settled frame it is ty_scan's slice (screen_try_scan.inc). Destroys every register but IY.
;           Interrupts and ports as the caller had them; no OS call but the lookups. Stack, the stub's return address counted,
;           interrupts off: a slice that applies a step, a last one landing included, 34 bytes on the stub OS and 40 on the
;           reference OS; one that closes by a hypothesis and lands 26 and 40.
; ty_phase  In: A = the log's step count, IX = the workspace. Out: A = TYF_REPLAY or TYF_MARK. Destroys BC DE HL.

TY_BUSY_LINE	.equ 4688
TY_START	.equ 183
TY_PER_SYNTAX	.equ 3
TY_PER_STEP	.equ 625

; In: TY_LOG, a log eg_open accepted. Out: carry set when a step applies an assertion the status table marks failed,
; found one step at a time with store_get through tyf_store_get; a step that closes by a hypothesis is out of the
; table's range, and a table that is absent or damaged marks nothing. Destroys every register but IY.
ty_failed:
	ld hl, (TY_LOG)
	ld de, TS_STEPS
	add hl, de
	ld b, (hl)
	inc b
	ld de, EG_LOG_HEADER - TS_STEPS
	add hl, de
	jr tf_test
tf_next:
	inc hl
	ld e, (hl)
	inc hl
	ld d, (hl)
	inc hl
	push hl
	push bc
	ex de, hl
	call tyf_store_get
	ld e, b
	pop bc
	pop hl
	or a
	jr nz, tf_test
	ld a, e
	cp 2
	scf
	ret z
tf_test:
	djnz tf_next
	or a
	ret

ty_phase:
	ld c, a
	ld a, (ix + V_NSYN)
	ld e, a
	ld d, 0
	ld h, d
	ld l, e
	add hl, hl
	add hl, de
	ld de, TY_START
	add hl, de
	ld de, TY_PER_STEP
	ld a, c
	or a
	jr z, tp_sum
	ld b, a
tp_add:
	add hl, de
	djnz tp_add
tp_sum:
	ld de, TY_BUSY_LINE + 1
	or a
	sbc hl, de
	ld a, TYF_MARK
	ret nc
	ld a, TYF_REPLAY
	ret

; In: A = a goal, FFh for none, TY_BASE. Out: A = that goal when it is open, else the first open goal, FFh for none.
; Destroys every register but IY.
ty_land:
	ld c, a
	call tyf_eg_goal
	or a
	jr nz, tl_after
	inc hl
	inc hl
	ld a, (hl)
	and 3
	jr nz, tl_after
	ld a, c
	ret
tl_after:
	ld a, $FF
	call tyf_eg_following
	ld a, e
	ret

try_idle:
	ld (TY_FRAME), hl
	push hl
	pop ix
	ld a, (ix + TYF_OPEN)
	cp TYF_REPLAY
	jr nc, ti_replay
	cp TYF_READY
	jp z, ty_scan
	jr ti_none
ti_replay:
	cp TYF_NOTICE
	jr nc, ti_none
	call ts_find
	jr c, ti_bad
	ld (TY_BASE), hl
	ld (TY_LOG), de
	ld ix, (TY_FRAME)
	ld a, (ix + TYF_OPEN)
	cp TYF_REPLAY
	jr nz, ti_step
	ld hl, TS_STEPS
	add hl, de
	ld a, (hl)
	ld ix, (TY_BASE)
	call ty_phase
	cp TYF_MARK
	jr nz, ti_step
	ld ix, (TY_FRAME)
	ld (ix + TYF_OPEN), a
	ld a, TYP_TITLE
	ld (scr_patch), a
	ld a, SCR_REDRAW
	scf
	ret
ti_step:
	ld hl, (TY_LOG)
	ld bc, 1
	call tyf_eg_replay
	cp EG_MORE
	jr z, ti_more
	or a
	jr nz, ti_bad
	ld ix, (TY_FRAME)
	ld a, (ix + TYF_GOAL)
	call ty_land
	ld (TY_GOAL), a
	jp tyu_land
ti_more:
	ld a, SCR_STAY
	scf
	ret
ti_none:
	xor a
	ret
ti_bad:
	ld ix, (TY_FRAME)
	ld l, (ix + TYF_LEN)
	ld h, (ix + TYF_LEN + 1)
	ld a, h
	or l
	jr z, ti_close
	call ts_abort
	jr ti_notice
ti_close:
	call ts_close
ti_notice:
	ld a, TYT_DAMAGED
	call te_tnotice
	ld a, SCR_REDRAW
	or a
	ret

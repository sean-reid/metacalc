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
; The estimate, in units of 256 T-states: 183 for the start, 425 for the draw of the goal the replay lands on (108,800), 3
; for each syntax axiom (790 each) and 625 for each step (160,000), over TY_BUSY_LINE = 4688 (1,200,000, 200 ms at 6 MHz). It
; reads the steps from the log's header and the syntax axioms from the workspace, which the start has set. The 425 stands in for
; a goal that is not known until the replay ends. Over ring's saved proofs and Undo by replay, with 82 units a byte, any figure
; from 400 to 450 leaves the fewest replays over 200 ms unmarked and marks none under 150 ms. The last slice's bytes are
; added to the 425, not put in its place: the two figures are fitted together.
;
; The last slice, the one in which eg_replay answers 0, knows the goal. When the mark is not up it adds 82 units (20,992
; T-states) for each byte of the goal's resolved term (ty_drawn: eg_goal and eg_resolve into TY_TERM, two engine calls and
; about 10,000 T-states; none, a goal the engine does not resolve and one past TY_TERM_ROOM, 192 bytes, count 0) to the
; estimate, and when the sum passes the line it does what the first slice does: sets byte 4 to TYF_MARK and answers
; SCR_REDRAW with carry set and scr_patch TYP_TITLE. The next idle call asks eg_replay again, which answers 0 again, finds the
; goal again and lands, so the picture with the mark is on the LCD while the settled frame's draw runs. That is one more idle
; call, 50,000 to 120,000 T-states in all with the mark's frame, and a key between the two is handled as between any two slices:
; the frame is TYF_MARK and only CLEAR acts. A landing under the line draws at once. The settled frame that follows has no
; mark, since the scan's mark is its own (screen_try_scan.inc) and goes up in the scan's first slice that leaves it running.
;
; The replay ends when eg_replay answers 0, and with no goal open the finish follows (ty_finish, screen_try_finish.inc),
; which a replay's frame enters at TYF_FINISH with the mark up as for a long replay. Otherwise the goal is then the frame's byte 5, the log header's goal for an open and
; the goal the undone group began on for an Undo, if that goal is open, else eg_following; eg_log_screen writes it to the
; log and the frame is the settled view of it, as tyu_land_view leaves it: the Tree view with the cursor on the goal's row (trv_cursor)
; when the replay began in the Tree view, else the Candidates view. A log whose step does not replay (the
; open's eg_open does not run the steps) is the notice "the saved proof is damaged", drawn by the screen itself, with the
; workspace deleted and the log cut back to the length in bytes 10 and 11, or closed when they are 0.
;
; The mark decision of try_idle and ty_phase stand in for proof_idle's busy account (screen_proof_idle.inc), whose mark is
; scr_patch 2, a redraw of row 0 by ppt_busy (screen_proof_part.inc); this screen's is the patch TYP_TITLE, and the draw of
; a pending frame with scr_patch not 0 clears row 0 and draws the title again, leaving the keys.
;
; try_idle  In: HL = the frame. A frame at TYF_FINISH calls eg_finish with A = 0 and a budget of 128 once a call (ti_finish).
;           Out: SCR_STAY with carry clear when nothing is pending; SCR_STAY with carry set while steps are left; SCR_REDRAW
;           with carry set once, for the mark, in the first slice or the last; SCR_REDRAW with carry clear when the replay ended or
;           failed; SCR_PUSH with the notice in scr_new, in the slice whose finish the engine refuses (tyi_over,
;           screen_try_finish.inc). For a settled frame it is ty_scan's slice (screen_try_scan.inc), and in
;           the Tree view the next row's patch while one lacks its formula (ty_tree, screen_try_tree.inc).
;           Destroys every register but IY.
;           Interrupts and ports as the caller had them; no OS call but the lookups. Stack, the stub's return address counted,
;           interrupts off: a slice that applies a step, a last one landing included, 34 bytes on the stub OS and 40 on the
;           reference OS; one that closes by a hypothesis and lands 26 and 40. The last slice of a replay that goes into the finish
;           (ty_finish) is as deep as one that applies a step; one whose finish is refused 34 and 42 (screen_try_finish.inc).
; ty_phase  In: A = the log's step count, IX = the workspace. Out: A = TYF_REPLAY or TYF_MARK. Destroys BC DE HL.
; ty_late   In: A = the log's step count, IX = the workspace, C = the bytes of the goal the replay lands on. Out: A as ty_phase,
;           for the estimate and the draw of that goal at 82 units a byte. Destroys BC DE HL.
; ty_drawn  In: TY_BASE, TY_LOG, TY_GOAL, a replay that has ended. Out: A = ty_late's answer for the goal it lands on, 0 bytes
;           for none, an unresolved goal and one past 192 bytes. Destroys every register but IY.

TY_BUSY_LINE	.equ 4688
TY_START	.equ 183
TY_LANDING	.equ 425
TY_PER_SYNTAX	.equ 3
TY_PER_STEP	.equ 625
TY_PER_BYTE	.equ 82

; In: TY_LOG, a log eg_open accepted, and ts_lib. Out: carry set when a step applies a theorem this library's status table
; marks failed, found one step at a time with store_get_own, or a step the table marks failed whose record the reader refuses.
; The record's kind is read for a step the table holds as 2 and for no other, so an axiom held as failed refuses nothing. A
; step that closes by a hypothesis is out of the table's range, and a table that is absent, archived, damaged or another
; library's marks nothing. Destroys every register but IY. The record read is 16 bytes of stack under the call, the lookup's
; 26 on the stub OS and 40 on the reference OS.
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
	ld de, ts_lib
	call tyf_store_get_own
	ld e, b
	pop bc
	pop hl
	or a
	jr nz, tf_test
	ld a, e
	cp 2
	jp nz, tf_test
	push hl
	push bc
	dec hl
	ld d, (hl)
	dec hl
	ld e, (hl)
	ex de, hl
	call tyf_lib_record
	pop bc
	pop hl
	or a
	jr nz, tf_barred
	ld a, (lr_dkind)
	or a
	jr z, tf_test
tf_barred:
	scf
	ret
tf_test:
	djnz tf_next
	or a
	ret

ty_phase:
	call ty_estimate
	jr ty_verdict

; In: A = the log's step count, IX = the workspace. Out: HL = the estimate in units. Destroys BC DE.
ty_estimate:
	ld c, a
	ld a, (ix + V_NSYN)
	ld e, a
	ld d, 0
	ld h, d
	ld l, e
	add hl, hl
	add hl, de
	ld de, TY_START + TY_LANDING
	add hl, de
	ld de, TY_PER_STEP
	ld a, c
	or a
	ret z
	ld b, a
te_add:
	add hl, de
	djnz te_add
	ret

; In: HL = an estimate in units. Out: A = TYF_MARK when it is over TY_BUSY_LINE, else TYF_REPLAY. Destroys DE HL.
ty_verdict:
	ld de, TY_BUSY_LINE + 1
	or a
	sbc hl, de
	ld a, TYF_MARK
	ret nc
	ld a, TYF_REPLAY
	ret

; In: A = the log's step count, IX = the workspace, BC = the bytes of the goal the replay lands on, B 0. Out: A as ty_phase
; answers for the estimate and the draw of that goal. Destroys BC DE HL.
ty_late:
	push bc
	call ty_estimate
	pop bc
	ld a, c
	or a
	jr z, tl_sum
	ld b, a
	ld de, TY_PER_BYTE
tl_add:
	add hl, de
	djnz tl_add
tl_sum:
	jr ty_verdict

; In: TY_BASE, TY_LOG, TY_GOAL, a replay that has ended with the mark not up. Out: A = ty_late's answer for the goal the
; replay lands on. A goal that is none, that the engine does not resolve or that is past the term's room counts 0 bytes.
; Destroys every register but IY.
ty_drawn:
	ld a, (TY_GOAL)
	inc a
	jr z, tg_none
	dec a
	call tyf_eg_goal
	or a
	jr nz, tg_none
	ld e, (hl)
	inc hl
	ld d, (hl)
	ex de, hl
	ld de, TY_TERM
	ld bc, TY_TERM_ROOM
	call tyf_eg_resolve
	or a
	jr z, tg_late
tg_none:
	ld bc, 0
tg_late:
	ld hl, (TY_LOG)
	ld de, TS_STEPS
	add hl, de
	ld a, (hl)
	ld ix, (TY_BASE)
	jr ty_late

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
	jp nz, ti_none
	bit 1, (ix + TYF_VIEW)
	jp z, ty_scan
	jp ty_tree
ti_replay:
	cp TYF_FINISH
	jp z, ti_finish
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
ti_mark:
	ld ix, (TY_FRAME)
	ld (ix + TYF_OPEN), TYF_MARK
ti_patch:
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
	inc a
	jp z, ty_finish
	ld ix, (TY_FRAME)
	ld a, (ix + TYF_OPEN)
	cp TYF_REPLAY
	jr nz, ti_landed
	call ty_drawn
	cp TYF_MARK
	jr z, ti_mark
ti_landed:
	jp tyu_land_view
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

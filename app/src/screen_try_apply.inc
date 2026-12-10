; The Try screen's Aply (screen_try.inc has the kind's header): Enter or F1 in the Candidates view with a goal on screen
; applies the assertion under the cursor to the goal, as Proving::apply in crates/mcui/src/screens/proving.rs does with the
; search on, the finish on and the candidates in the section's order. Like Use (screen_try_step.inc) it looks up the workspace and the log fresh
; with ts_find and uses the addresses at once.
;
; In this order, each refusal a notice titled "Apply" that changes nothing: a bare unknown for the goal ("Not known yet"),
; no row under the cursor, which is an empty list or one still empty while it fills ("No candidate"), the row's
; status, asked of ty_status (screen_try_marks.inc) before any engine call ("It has not been checked" for unchecked, "It failed its
; check" for failed), a log of EG_MAX_STEPS steps ("Its proof is too large" before anything runs, since eg_restore must not
; follow a step the log could not take). Then eg_save, eg_apply with no hook, eg_log_append with the group mark and the
; assertion's number as the step's word (a close sets bit 14 of it), eg_following, eg_log_screen and the landing
; (tyu_land), or the finish (ty_finish, screen_try_finish.inc) when no goal is left: the frame holds the goal that follows, the Candidates view, both cursors 0 and a new scan, whose list is empty.
; An engine refusal is the notice of the model's refusal and leaves the session and the log as they were; eg_save has put the
; copy before the step over the one that was valid, so the next Undo replays. The scan's state is the block's, which the
; engine's call leaves alone, so after a refusal the list is as it was and the scan goes on.
;
; Aply shares EG_FIXED and the engine's scratch with the scan, which reloads the key and the arities from the block at every
; slice and keeps nothing else there, so a landing's ty_reset, which empties the block and resolves the new goal, is all the
; scan needs after it.
;
; In: E = the frame's goal byte, TY_FRAME. Out: A = SCR_REDRAW, SCR_PUSH with the notice in scr_new, or SCR_STAY. Interrupts
; and ports as the caller had them. Stack, the stub's return address counted, interrupts off: 32 bytes on the stub OS and 46 on the
; reference OS at the deepest instruction; an interrupt taken adds the handler's frame, the stub OS handler's 4 bytes,
; up to 16 on the reference OS as forced in screen_dist.inc; neither is measured in this screen. Destroys every register but IY. A step that ends the proof runs the finish (ty_finish) in the key and is as deep, with
; nothing to bind, with an unknown to bind and with the finish refused.
;
; Cost on the reference OS at 6 MHz, key to the end of the blit of the new goal's frame, which the scan's first slice does not
; join: the fixture's five steps 334,846 to 482,158 T-states with 8 to 11 engine calls each; over 130 steps of ring's own
; proofs, each reached through its saved prefix, the median is 642,614, the 99th percentile 1,795,031 and the worst 2,907,863
; (485 ms, step 18 of tfrlem5).

tyk_aply:
	inc e
	jp z, tyu_stay
	call ts_find
	jp c, tyu_stay
	ld (TY_BASE), hl
	ld de, EG_SIZE
	add hl, de
	push hl
	pop ix
	ld c, TYT_UNKNOWN
	ld a, (ix + CB_UNK)
	or a
	jr nz, tya_note
	ld hl, (TY_FRAME)
	ld de, TYF_CUR
	add hl, de
	ld a, (hl)
	ld c, TYT_NOROW
	cp (ix + CB_COUNT)
	jr nc, tya_note
	ld l, a
	ld h, 0
	ld d, h
	ld e, l
	add hl, hl
	add hl, de
	push ix
	pop de
	add hl, de
	ld de, CB_LIST
	add hl, de
	ld e, (hl)
	inc hl
	ld d, (hl)
	ex de, hl
	push hl
	call ty_status
	jr z, tya_find
	ld c, TYT_UNCHECKED
	dec a
	jr z, tya_barred
	ld c, TYT_BARRED
tya_barred:
	pop hl
tya_note:
	ld b, NOTICE_TRY
	ld a, KIND_NOTICE
	jp tyf_push
tya_find:
	call ts_find
	jr c, tya_lost
	ld (TY_BASE), hl
	ld (TY_LOG), de
	call tyu_room
	jr nc, tya_big
	call tyf_eg_save
	or a
	jr nz, tya_lost
	ld ix, (TY_FRAME)
	ld a, (ix + TYF_GOAL)
	pop hl
	push hl
	ld de, 0
	call tyf_eg_apply
	pop de
	or a
	jp z, tyu_logged
	call tyu_why
	ld a, c
	add a, TYT_APPLY_SHIFT
	ld c, a
	jr tya_note
tya_big:
	pop hl
	ld c, TYT_BIG_A
	jr tya_note
tya_lost:
	pop hl
	jp tyu_stay

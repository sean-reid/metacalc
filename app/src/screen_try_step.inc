; The Try screen's step and its undo (screen_try.inc has the kind's header): Use, and Undo by the copy the step took.
; Both look up the workspace and the log fresh with ts_find and use the addresses at once; neither makes an OS call.
;
; Use, Enter or F1 in the Hyps view with a goal on screen and a hypothesis under the cursor, in this order: the
; hypothesis (eg_hyp), a log of EG_MAX_STEPS steps (the notice "Its proof is too large" before anything runs, since
; eg_restore must not follow a step the log could not take), eg_save, the engine's close of the goal by the hypothesis
; (eg_close), eg_log_append with the group mark (the AppVar's data is the log, made EG_LOG_MAX long at the open, so
; the append is an in-place write and the step needs no free RAM), eg_following, eg_log_screen. The frame then holds
; that goal, the Candidates view and the first hypothesis. An engine refusal is the notice of the model's refusal, titled
; "Use", and leaves the session's tables and variables and the log as they were; eg_save has put the copy before the step
; over the one that was valid, so the next undo replays.
;
; Undo, F4, in any of the three views with or without a goal: eg_restore puts the copy back and cuts the log by its last group. With
; no valid copy (a refused Use in between) eg_undo cuts the log and starts a fresh session and the frame goes to TYF_REPLAY,
; which try_idle (screen_try_replay.inc) replays one step a call. The goal shown is the one the group began on,
; which is open again. A log with no step answers "Nothing to undo" before any engine call, which leaves the workspace's
; bytes as they were, and so does a status of eg_restore or eg_undo that is not 0.
;
; The landing, tyu_land, is the end of Use, Aply and Go and puts the Candidates view up; tyu_land_view, the end of Undo by restore
; and of a replay, keeps the Tree view when the frame is in it, with the cursor on the row of the goal landed on (trv_cursor).
;
; Aply (screen_try_apply.inc) ends as Use does: tyu_logged appends the step, finds the next goal and lands, or runs the finish when none is open, and tyu_why maps an engine
; status to the notice's number. tyu_room says whether the log has room for another step.
;
; In: E = the frame's goal byte for Use, TY_FRAME. Out: A = SCR_REDRAW, SCR_PUSH with the notice in scr_new, or SCR_STAY.
; Interrupts and ports as the caller had them. Stack, the stub's return address counted, interrupts off: 26 bytes on the
; stub OS (32 for Undo by replay) and 40 on the reference OS; an interrupt taken adds the handler's frame, the stub OS handler's 4 bytes,
; up to 16 on the reference OS as forced in screen_dist.inc; neither is measured in this screen. Destroys every register but IY. A Use that ends the proof runs the finish in the key and is as deep; one whose finish is refused is 28 bytes on the stub OS and 42 on the reference OS.

tyu_stay:
	ld a, SCR_STAY
	ret
tyk_use:
	inc e
	jr z, tyu_stay
	call ts_find
	jr c, tyu_stay
	ld (TY_BASE), hl
	ld (TY_LOG), de
	ld ix, (TY_FRAME)
	ld a, (ix + TYF_AT)
	call tyf_eg_hyp
	or a
	jr nz, tyu_stay
	call tyu_room
	jr nc, tyu_big
	call tyf_eg_save
	or a
	jr nz, tyu_stay
	ld ix, (TY_FRAME)
	ld a, (ix + TYF_AT)
	ld l, a
	ld h, 0
	ld a, (ix + TYF_GOAL)
	call tyf_eg_close
	or a
	jr nz, tyu_refused
	ld ix, (TY_FRAME)
	ld e, (ix + TYF_AT)
	ld d, $40

; In: DE = the step's word, TY_BASE, TY_LOG, TY_FRAME. Appends the step to the log as the first of its group, finds the goal
; that follows the frame's and lands on it (tyu_land). Out: as tyk_use. Destroys every register but IY.
tyu_logged:
	ld ix, (TY_FRAME)
	ld a, (ix + TYF_GOAL)
	or $80
	ld hl, (TY_LOG)
	call tyf_eg_log_append
	or a
	jr nz, tyu_stay
	ld ix, (TY_FRAME)
	ld a, (ix + TYF_GOAL)
	call tyf_eg_following
	ld a, e
	ld (TY_GOAL), a
	inc a
	jp z, ty_finish
	jp tyu_land

; In: TY_LOG. Out: carry set when the log has room for another step.
tyu_room:
	ld hl, (TY_LOG)
	ld bc, TS_STEPS
	add hl, bc
	ld c, (hl)
	inc hl
	ld b, (hl)
	ld a, b
	or a
	ret nz
	ld a, c
	cp EG_MAX_STEPS
	ret

tyu_big:
	ld c, TYT_BIG
	jr tyu_push
tyu_refused:
	call tyu_why
	jr tyu_push

; In: A = a refused step's status. Out: C = the number of its notice, for Use's title.
tyu_why:
	ld c, TYT_BIG
	cp EG_CAP_CONDS
	ret z
	cp EG_CAP_GOALS
	jr c, tyu_other
	cp EG_CONSTRUCTOR
	ret c
	ld c, TYT_NOMATCH
	cp EG_DISTINCT
	ret c
	ld c, TYT_DISTINCT
	ret z
	ld c, TYT_BIG
	cp EG_TOO_LARGE
	ret z
	ld c, TYT_SEARCH
	cp EG_SEARCH
	ret z
tyu_other:
	ld c, TYT_REFUSED
	ret
tyu_push:
	ld b, NOTICE_TRY
	ld a, KIND_NOTICE
	jp tyf_push

tyk_undo:
	call ts_find
	jp c, tyu_nothing
	ld (TY_BASE), hl
	ld (TY_LOG), de
	ex de, hl
	ld bc, TS_STEPS
	add hl, bc
	ld a, (hl)
	inc hl
	or (hl)
	jp z, tyu_nothing
	ld hl, (TY_LOG)
	call tyf_eg_restore
	or a
	jr z, tyu_began
	cp EG_NO_SNAP
	jp nz, tyu_nothing
	ld hl, (TY_LOG)
	call tyf_eg_undo
	or a
	jr nz, tyu_nothing
	ld a, e
	ld (TY_GOAL), a
	ld hl, (TY_LOG)
	call tyf_eg_log_screen
	ld ix, (TY_FRAME)
	ld a, (TY_GOAL)
	ld (ix + TYF_GOAL), a
	xor a
	ld (ix + TYF_LEN), a
	ld (ix + TYF_LEN + 1), a
	ld ix, (TY_FRAME)
	ld (ix + TYF_OPEN), TYF_REPLAY
	ld a, SCR_REDRAW
	ret
tyu_began:
	ld a, e
	ld (TY_GOAL), a
tyu_land_view:
	ld ix, (TY_FRAME)
	ld a, (ix + TYF_VIEW)
	cp TYF_TREE
	jr nz, tyu_land
	call tyu_land
	ld ix, (TY_FRAME)
	ld (ix + TYF_VIEW), TYF_TREE
	call trv_cursor
	ld a, SCR_REDRAW
	ret
tyu_land:
	ld a, (TY_GOAL)
	inc a
	jr z, tl_kept
	dec a
	ld hl, (TY_LOG)
	call tyf_eg_log_screen
tl_kept:
	call ty_reset
	ld ix, (TY_FRAME)
	ld a, (TY_GOAL)
	ld (ix + TYF_GOAL), a
	xor a
	ld (ix + TYF_OPEN), TYF_READY
	ld (ix + TYF_LEN), a
	ld (ix + TYF_LEN + 1), a
	ld (ix + TYF_VIEW), a
	ld (ix + TYF_AT), a
	ld (ix + TYF_TOP), a
	ld (ix + TYF_CUR), a
	ld (ix + TYF_FIRST), a
	ld a, SCR_REDRAW
	ret
tyu_nothing:
	ld c, TYT_UNDO
	jp tyu_push

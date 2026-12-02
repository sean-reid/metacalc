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
; Undo, F4, in either view with or without a goal: eg_restore puts the copy back and cuts the log by its last group. With
; no valid copy (a refused Use in between) eg_undo cuts the log and starts a fresh session, and eg_replay with no limit
; replays what is left: the steps a session of this screen holds are few. The goal shown is the one the group began on,
; which is open again. A log with no step answers "Nothing to undo" before any engine call, which leaves the workspace's
; bytes as they were, and so does a status of eg_restore or eg_undo that is not 0.
;
; In: E = the frame's goal byte for Use, TY_FRAME. Out: A = SCR_REDRAW, SCR_PUSH with the notice in scr_new, or SCR_STAY.
; Interrupts and ports as the caller had them. Stack, the stub's return address counted: 26 bytes on the stub OS (28 for
; Undo by replay) and 40 on the reference OS, each plus 2 and the handler's for an interrupt taken. Destroys every
; register but IY.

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
	ld ix, (TY_BASE)
	call eg_hyp
	or a
	jr nz, tyu_stay
	ld hl, (TY_LOG)
	ld bc, TS_STEPS
	add hl, bc
	ld c, (hl)
	inc hl
	ld b, (hl)
	ld a, b
	or a
	jr nz, tyu_big
	ld a, c
	cp EG_MAX_STEPS
	jr nc, tyu_big
	ld ix, (TY_BASE)
	call eg_save
	or a
	jr nz, tyu_stay
	ld ix, (TY_FRAME)
	ld a, (ix + TYF_AT)
	ld l, a
	ld h, 0
	ld a, (ix + TYF_GOAL)
	ld ix, (TY_BASE)
	call eg_close
	or a
	jr nz, tyu_refused
	ld ix, (TY_FRAME)
	ld e, (ix + TYF_AT)
	ld a, (ix + TYF_GOAL)
	or $80
	ld d, $40
	ld hl, (TY_LOG)
	ld ix, (TY_BASE)
	call eg_log_append
	or a
	jr nz, tyu_stay
	ld ix, (TY_FRAME)
	ld a, (ix + TYF_GOAL)
	ld ix, (TY_BASE)
	call eg_following
	ld a, e
	ld (TY_GOAL), a
	jp tyu_land

tyu_big:
	ld c, TYT_BIG
	jr tyu_push
tyu_refused:
	ld c, TYT_BIG
	cp EG_CAP_CONDS
	jr z, tyu_push
	cp EG_CAP_GOALS
	jr c, tyu_other
	cp EG_CONSTRUCTOR
	jr c, tyu_push
	ld c, TYT_NOMATCH
	cp EG_DISTINCT
	jr c, tyu_push
	ld c, TYT_DISTINCT
	jr z, tyu_push
	ld c, TYT_BIG
	cp EG_TOO_LARGE
	jr z, tyu_push
tyu_other:
	ld c, TYT_REFUSED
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
	ld ix, (TY_BASE)
	call eg_restore
	or a
	jr z, tyu_began
	cp EG_NO_SNAP
	jr nz, tyu_nothing
	ld hl, (TY_LOG)
	ld ix, (TY_BASE)
	call eg_undo
	or a
	jr nz, tyu_nothing
	ld a, e
	ld (TY_GOAL), a
	ld hl, (TY_LOG)
	ld ix, (TY_BASE)
	call eg_log_screen
	ld ix, (TY_FRAME)
	ld a, (TY_GOAL)
	ld (ix + TYF_GOAL), a
	xor a
	ld (ix + TYF_LEN), a
	ld (ix + TYF_LEN + 1), a
	ld hl, (TY_LOG)
	ld bc, TS_STEPS
	add hl, bc
	ld a, (hl)
	ld ix, (TY_BASE)
	call ty_phase
	ld ix, (TY_FRAME)
	ld (ix + TYF_OPEN), a
	ld a, SCR_REDRAW
	ret
tyu_began:
	ld a, e
	ld (TY_GOAL), a
tyu_land:
	ld hl, (TY_LOG)
	ld ix, (TY_BASE)
	ld a, (TY_GOAL)
	call eg_log_screen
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
	ld a, SCR_REDRAW
	ret
tyu_nothing:
	ld c, TYT_UNDO
	jp tyu_push

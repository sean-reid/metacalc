; The Try screen's finish (screen_try.inc has the kind's header): when a step or a replay leaves no goal open, the engine's
; finish (eg_finish, eg/eg.z80) gives the unknowns left a variable each, as Trial::bind_unknowns does for the model's Proving
; with its finish on. ty_finish runs it, in slices of EG_FIN_BUDGET visits.
;
; ty_finish  In: TY_BASE, TY_LOG, TY_FRAME, a log with its steps, and no goal open; the frame is a key's, settled (TYF_READY), or a
;            replay's (TYF_REPLAY or TYF_MARK). Out: as tyu_logged. A key's frame has bytes 10 and 11 zeroed first, since the Tree
;            view's rows and Go flag are in them; a replay's frame keeps them, the log's length. It writes FFh to the log's header,
;            calls eg_finish with A = 1, and then:
;            done at once: the landing below;
;            EG_MORE: the estimate of tyi_estimate. Under the line it calls eg_finish again at once, with A = 0, until it is
;            done or 3 calls have spent 384 visits; over it, or after that, the frame is TYF_FINISH. A frame that was a
;            replay's TYF_REPLAY goes to TYF_FINISH with the title's patch, which puts the mark up (SCR_REDRAW, carry set); one
;            that was TYF_MARK goes on as it is (SCR_STAY, carry set); a key's frame is drawn whole (SCR_REDRAW);
;            EG_SEARCH or EG_TOO_LARGE: tyi_over, the notice and the step taken back (SCR_PUSH); EG_SEARCH is the model's refusal,
;            EG_TOO_LARGE the engine's own cap;
;            any other status (a failure of the reader): ti_bad (screen_try_replay.inc), the notice "the saved proof is damaged".
; ti_bad finds bytes 10 and 11 as follows, from every way into it in the finish: from the first call of ty_finish and from the
; second and third of its direct run, a key's frame is TYF_READY and holds 0 and 0, so the log is kept with the steps it has; a
; replay's frame is TYF_REPLAY or TYF_MARK and holds the log's length, which the log is cut back to. From ti_finish, whether its
; call refuses or its lookup fails, the frame is TYF_FINISH and holds what the frame it was had: 0 and 0 after a key, the log's
; length after a replay.
; The landing, with B unknowns left and C = the verdict V_FIN: the header's byte 11 becomes FEh when B is 0 and C is 1,
; else it stays FFh; the frame's goal is FFh either way; tyu_land_view then draws the frame.
; ti_finish, in try_idle for a frame at TYF_FINISH, calls eg_finish with A = 0 and a budget of 128 once, and answers a
; replay slice's way: SCR_STAY with carry set while it is cut, ti_bad for a status that is not EG_SEARCH or EG_TOO_LARGE,
; tyi_over for those two, else the landing. The pending frame draws the title with its mark and calls no engine entry, so
; only eg_finish runs between two slices; only CLEAR acts. Between two calls of a direct run (in the key, or in a replay's last
; slice) only eg_unbound runs, which writes nothing; between two idle slices no entry runs.
; Stack, the stub's return address counted, interrupts off: ti_finish's slice that lands 26 bytes on the stub OS and 40 on the reference
; OS; a slice that is cut makes the same calls and no landing, and is no deeper. A refused finish adds tyk_undo's calls to
; ty_finish's: Aply's key 32 and 46, Use's key 28 and 42, ti_finish's slice 34 and 42 and a replay's last slice 34 and 42.
; tyi_over  In: A = EG_SEARCH or EG_TOO_LARGE from eg_finish, TY_BASE, TY_LOG, TY_FRAME, the log with the step that closed the last
;           goal. Out: A = SCR_PUSH with the notice in scr_new, titled by that step: bit 14 of its word, read before the cut,
;           says a close by a hypothesis ("Use") or an apply ("Apply"), and EG_SEARCH has the text of its own. The push is made
;           first, then tyk_undo takes the step back: eg_restore when a copy is valid and the frame lands on the goal the
;           step began on, else eg_undo, which leaves the frame at TYF_REPLAY with the session fresh to replay. SCR_PUSH
;           replaces the answer tyk_undo gives. When tyk_undo ends in tyu_nothing (eg_undo's start refused by the reader),
;           "Nothing to undo" lies over the titled notice and the frame is not at TYF_REPLAY. Destroys every register but IY.
;           Interrupts and ports as the caller had them.
;           Stack as the line above.
; tyi_estimate  In: TY_BASE, B = the unknowns left unbound. Out: carry set when the finish is over the line. Destroys every
;            register but IY.
; The estimate, in units of 256 T-states, of what the finish still costs: TYI_BASE for the setup, then each unknown left costs
; TYI_UNK and TYI_COND for each condition not marked done, then TYI_STORED for each condition stored, against TYI_LINE
; (600,000 T-states, 100 ms at 6 MHz). A sum that carries out of 16 bits is over.

EG_FIN_BUDGET	.equ 128
TYI_BASE	.equ 117
TYI_UNK		.equ 23
TYI_COND	.equ 55
TYI_STORED	.equ 94
TYI_LINE	.equ 2343

ty_finish:
	ld ix, (TY_FRAME)
	ld a, (ix + TYF_OPEN)
	cp TYF_REPLAY
	jr nc, tyi_start
	xor a
	ld (ix + TYF_LEN), a
	ld (ix + TYF_LEN + 1), a
tyi_start:
	ld hl, (TY_LOG)
	ld a, $FF
	call tyf_eg_log_screen
	ld a, 1
	call tyi_call
	jr z, tyi_cut
tyi_ended:
	or a
	jr z, tyi_done
	cp EG_SEARCH
	jp z, tyi_over
	cp EG_TOO_LARGE
	jp z, tyi_over
	jp ti_bad
tyi_done:
	ld a, b
	or a
	jr nz, tyi_land
	dec c
	jr nz, tyi_land
	ld hl, (TY_LOG)
	ld a, $FE
	call tyf_eg_log_screen
tyi_land:
	ld a, $FF
	ld (TY_GOAL), a
	jp tyu_land_view
tyi_cut:
	call tyf_eg_unbound
	call tyi_estimate
	jr c, tyi_pending
	xor a
	call tyi_call
	jr nz, tyi_ended
	xor a
	call tyi_call
	jr nz, tyi_ended
tyi_pending:
	ld ix, (TY_FRAME)
	ld a, (ix + TYF_OPEN)
	ld (ix + TYF_OPEN), TYF_FINISH
	ld (ix + TYF_GOAL), $FF
	cp TYF_REPLAY
	jp z, ti_patch
	cp TYF_MARK
	jr nz, tyi_key
	ld a, SCR_STAY
	scf
	ret
tyi_key:
	ld a, SCR_REDRAW
	scf
	ret

; In: A = 1 to start, 0 to go on. Calls eg_finish with the slice's budget. Out: Z when it answers EG_MORE, else NZ with A its
; status and B, C as it gives them.
tyi_call:
	ld bc, EG_FIN_BUDGET
	call tyf_eg_finish
	cp EG_MORE
	ret

ti_finish:
	call ts_find
	jp c, ti_bad
	ld (TY_BASE), hl
	ld (TY_LOG), de
	xor a
	call tyi_call
	jr nz, tyi_ended
	ld a, SCR_STAY
	scf
	ret

tyi_estimate:
	push bc
	ld ix, (TY_BASE)
	ld b, (ix + V_NCOND)
	ld hl, (TY_BASE)
	ld de, EG_DONE
	add hl, de
	ld c, 0
	ld a, b
	or a
	jr z, tye_count
	ld e, 1
tye_bit:
	ld a, (hl)
	and e
	jr nz, tye_marked
	inc c
tye_marked:
	sla e
	jr nz, tye_more
	inc hl
	ld e, 1
tye_more:
	djnz tye_bit
tye_count:
	ld hl, TYI_UNK
	ld de, TYI_COND
	ld a, c
	or a
	jr z, tye_times
tye_cond:
	add hl, de
	dec a
	jr nz, tye_cond
tye_times:
	pop bc
	ex de, hl
	ld hl, 0
	ld a, b
	or a
	jr z, tye_stored
tye_unk:
	add hl, de
	ret c
	dec a
	jr nz, tye_unk
tye_stored:
	ld de, TYI_BASE
	add hl, de
	ret c
	ld de, TYI_STORED
	ld b, (ix + V_NCOND)
	ld a, b
	or a
	jr z, tye_line
tye_add:
	add hl, de
	ret c
	djnz tye_add
tye_line:
	ld de, TYI_LINE + 1
	or a
	sbc hl, de
	ccf
	ret

tyi_over:
	call tyu_why
	ld hl, (TY_LOG)
	ld de, TS_STEPS
	add hl, de
	ld e, (hl)
	ld d, 0
	ld h, d
	ld l, e
	add hl, hl
	add hl, de
	ld de, (TY_LOG)
	add hl, de
	ld de, EG_LOG_HEADER - 1
	add hl, de
	bit 6, (hl)
	jr nz, tyi_titled
	ld a, c
	add a, TYT_APPLY_SHIFT
	cp TYT_SEARCH + TYT_APPLY_SHIFT
	jr nz, tyi_apply
	ld a, TYT_SEARCH_A
tyi_apply:
	ld c, a
tyi_titled:
	call tyu_push
	call tyk_undo
	ld a, SCR_PUSH
	ret

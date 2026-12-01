; The proof screen's idle routine: the dispatch, the open, the walk and the find (screen_proof.inc has the phases
;   and the variables).

#ifdef LIBRARY
; In: HL = the frame, interrupts on. Out: A and carry as scr_idle takes them, interrupts on: SCR_STAY with carry set
; while a phase is left, SCR_REDRAW with carry clear when the view is settled or a notice has replaced the screen,
; SCR_STAY with carry clear when nothing is pending (PVW_PHASE is 0: the routine reads it and returns, 2 bytes of
; stack). Before a call while the mark is not shown it adds the call's estimate (screen_proof_cost.inc) to PVW_COST.
; When the sum passes PVW_SLOW_LINE and the pending frame has not been drawn (bit 2 of PVW_FLAGS) it answers
; SCR_REDRAW with carry set, scr_patch 0, instead of running the phase: the draw is the pending frame, once, and
; PVW_COST becomes the account before the call plus PVW_START. With the pending frame drawn, a sum past
; PVW_BUSY_LINE answers SCR_REDRAW with carry set and scr_patch 2 instead of running the phase: the mark, once.
; Runs the one phase PVW_PHASE names, each a routine below that ends the call by jumping to pi_goto, pi_notice,
; pi_error or returning its own answer. Destroys AF BC DE HL IX. Writes PVW_FRAME, then what its phase writes.
proof_idle:
	ld (PVW_FRAME), hl
	ld a, (PVW_PHASE)
	or a
	ret z
	ld hl, PVW_FLAGS
	bit 1, (hl)
	jr nz, pi_run
	call proof_estimate
	ld de, (PVW_COST)
	add hl, de
	jr nc, pi_account
	ld hl, 0FFFFh
pi_account:
	ld a, (PVW_FLAGS)
	ld de, PVW_SLOW_LINE + 1
	bit 2, a
	jr z, pi_line
	ld de, PVW_BUSY_LINE + 1
pi_line:
	push hl
	or a
	sbc hl, de
	pop hl
	jr c, pi_store
	bit 2, a
	jr z, pi_slow
	ld (PVW_COST), hl
	ld hl, PVW_FLAGS
	set 1, (hl)
	ld a, 2
	ld (scr_patch), a
	jr pi_redraw
pi_slow:
	ld hl, PVW_FLAGS
	set 2, (hl)
	ld hl, (PVW_COST)
	ld de, PVW_START
	add hl, de
	ld (PVW_COST), hl
pi_redraw:
	ld a, SCR_REDRAW
	scf
	ret
pi_store:
	ld (PVW_COST), hl
pi_run:
	ld a, (PVW_PHASE)
	add a, a
	ld l, a
	ld h, 0
	ld de, pi_phases - 2
	add hl, de
	ld e, (hl)
	inc hl
	ld d, (hl)
	ex de, hl
	jp (hl)

pi_phases:
	.dw pi_fm, pi_open, pi_walk0, pi_walk, pi_find, pi_drop, pi_build, pi_nodes, pi_fit

; In: A = the next phase. Out: PVW_PHASE = A, A = SCR_STAY (0) and carry set, returned to the idle call's caller.
; Destroys AF.
pi_goto:
	ld (PVW_PHASE), a
	xor a
	scf
	ret

; In: A = a status. Replaces the screen by the error notice, the status its parameter byte, and returns to the idle
; call's caller as pi_replace does. Destroys all.
pi_error:
	ld c, a
	ld b, NOTICE_ERROR
	jr pi_replace

; In: B = a notice's number. Replaces the screen by it with parameter byte 0 and returns to the idle call's caller:
; screen_make writes the notice's frame over the proof frame, then scr_refresh runs, and the answer is
; SCR_REDRAW with carry clear. Destroys all. The proof screen's frame is gone: the notice's CLEAR pops to the
; theorem screen.
pi_notice:
	ld c, 0
pi_replace:
	ld hl, (PVW_FRAME)
	ld a, KIND_NOTICE
	call screen_make
	call scr_refresh
	ld a, SCR_REDRAW
	or a
	ret

pi_fm:
	call far_fm_drop
	ld b, a
	or a
	ld a, PH_WALK0
	jr z, pi_goto
	djnz pi_fm_bad
	ld a, PH_OPEN
	jr pi_goto
pi_fm_bad:
	ld a, b
	jr pi_error

pi_open:
	call far_fm_open
	or a
	jr nz, pi_error
	ld a, PH_WALK0
	jr pi_goto

pi_walk0:
	call proof_tc
	or a
	jr nz, pi_error
	ld a, (PVW_TC)
	inc a
	ld b, NOTICE_SYNTAX
	jr z, pi_notice
	ld ix, (PVW_FRAME)
	ld l, (ix + 2)
	ld h, (ix + 3)
	ld a, (PVW_TC)
	ld bc, PVW_WALK_BUDGET
	ld de, FM_SCRATCH
	call far_pw_shape
	jr pi_walked
pi_walk:
	ld bc, PVW_WALK_BUDGET
	ld de, FM_SCRATCH
	call far_pw_more
pi_walked:
	or a
	jr z, pi_shaped
	cp PVW_ST_MORE
	jr nz, pi_refused
	ld a, PH_WALK
	jr pi_goto
pi_shaped:
	ld hl, FM_SCRATCH + 5
	ld de, PVW_TOTAL
	ld bc, 3
	ldir
	ld a, PH_FIND
	jp pi_goto
pi_refused:
	ld c, a
	ld hl, pi_refusals
pi_refusal:
	ld a, (hl)
	inc hl
	or a
	jr z, pi_refusal_error
	cp c
	ld b, (hl)
	inc hl
	jr nz, pi_refusal
	jp pi_notice
pi_refusal_error:
	ld a, c
	jp pi_error

; Each refusal of the walk and the notice it is: the status, the notice. The axiom, the syntax statement, the
; proof too large for a cap and the proof the walk cannot read.
pi_refusals:
	.db 9, NOTICE_AXIOM, 42, NOTICE_SYNTAX
	.db 38, NOTICE_LARGE, 39, NOTICE_LARGE, 40, NOTICE_LARGE, 43, NOTICE_LARGE
	.db 44, NOTICE_LARGE, 49, NOTICE_LARGE, 50, NOTICE_LARGE, 51, NOTICE_LARGE
	.db 32, NOTICE_VERIFY, 33, NOTICE_VERIFY, 34, NOTICE_VERIFY, 35, NOTICE_VERIFY
	.db 36, NOTICE_VERIFY, 37, NOTICE_VERIFY, 41, NOTICE_VERIFY
	.db 0

; PH_FIND. Out: SCR_STAY with carry set, or a notice. Writes the variables and frame bytes screen_proof.inc names
;   for it,
; and byte 8's high four bits and bytes 4 to 6, 11 to 13 and 15 when it goes up for a Left asked before it
;   (proof_left_write).
pi_find:
	ld ix, (PVW_FRAME)
	call proof_place
	ld de, FM_SCRATCH
	call far_pw_find
	or a
	jp nz, pi_error
	ld ix, (PVW_FRAME)
	ld a, (FM_SCRATCH)
	ld (PVW_GOAL), a
	ld hl, (FM_SCRATCH + 1)
	ld (PVW_BY), hl
	ld a, (FM_SCRATCH + 11)
	ld (PVW_N), a
	ld a, (FM_SCRATCH + 10)
	ld (ix + 14), a
	push ix
	pop hl
	ld de, 11
	add hl, de
	ex de, hl
	ld hl, FM_SCRATCH + 7
	ld bc, 3
	ldir
	ld a, (PVW_N)
	or a
	jr z, pif_copied
	ld c, a
	ld b, 0
	ld hl, FM_SCRATCH + 16
	ld de, PVW_SUBS
	ldir
	ld a, (PVW_N)
	ld b, a
	ld hl, FM_SCRATCH + 47
	ld de, PVW_PLACES
pif_place:
	ld a, (hl)
	sub 1
	ld (de), a
	inc hl
	inc de
	ld a, (hl)
	sbc a, 0
	ld (de), a
	inc hl
	inc de
	ld a, (hl)
	sbc a, 0
	ld (de), a
	inc hl
	inc de
	djnz pif_place
pif_copied:
	ld a, (PVW_N)
	ld l, a
	ld h, 0
	ld de, FM_SCRATCH
	call app_dec16
	ld a, UI_FONT_CH_2E
	ld (de), a
	inc de
	xor a
	ld (de), a
	ld hl, FM_SCRATCH
	call far_ui_text_width
	ld a, l
	add a, 2
	ld (PVW_INDENT), a
	ld ix, (PVW_FRAME)
	ld a, (ix + 8)
	and 0F0h
	jr z, pif_drop
	sub 10h
	ld b, a
	ld a, (ix + 8)
	and 0Fh
	or b
	ld (ix + 8), a
	ld a, (ix + 11)
	or (ix + 12)
	or (ix + 13)
	jr nz, pif_left
	ld a, (ix + 8)
	and 0Fh
	ld (ix + 8), a
	jr pif_drop
pif_left:
	call proof_left_write
	ld a, PH_FM
	jp pi_goto
pif_drop:
	ld a, PH_DROP
	jp pi_goto
#endif

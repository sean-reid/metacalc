; The proof screen's idle routine, the goal build, the node tables and the fit (screen_proof.inc has the phases and
;   the variables).

#ifdef LIBRARY
; Each phase here answers as proof_idle does and destroys AF BC DE HL IX; the variables each writes are in
; screen_proof.inc. PH_DROP starts the build with PVW_I, PVW_STORED and PVW_TOK 0, bit 0 of PVW_FLAGS clear (the other bits as they were)
; and PVW_INSTORE 1.
pi_drop:
	call far_fm_drop
	or a
	jp nz, pi_error
	ld (PVW_I), a
	ld (PVW_STORED), a
	ld hl, 0
	ld (PVW_TOK), hl
	ld hl, PVW_FLAGS
	res 0, (hl)
	inc a
	ld (PVW_INSTORE), a
	ld a, PH_BUILD
	jp pi_goto

; PH_BUILD: one pw_goal or pw_goal_more call for statement PVW_I, then fm_put in the same call when it finished
; the goal. 45 sets bit 0
; of PVW_FLAGS and stays; a goal finished or cut by a cap clears it. After a statement it goes on to PVW_I + 1, and to
; PH_NODES after PVW_I = PVW_N or a cap on a subgoal.
pi_build:
	ld a, (PVW_I)
	or a
	ld a, (PVW_GOAL)
	jr z, pib_number
	ld a, (PVW_I)
	dec a
	ld e, a
	ld d, 0
	ld hl, PVW_SUBS
	add hl, de
	ld a, (hl)
pib_number:
	ld de, FM_SCRATCH
	ld bc, PVW_GOAL_BUDGET
	ld hl, PVW_FLAGS
	bit 0, (hl)
	jr nz, pib_more
	call far_pw_goal
	jr pib_status
pib_more:
	call far_pw_goal_more
pib_status:
	or a
	jr z, pib_put
	cp PVW_ST_MORE
	jr z, pib_cut_more
	cp PVW_ST_BIG
	jr z, pib_limit
	cp PVW_ST_FULL
	jp nz, pi_error
	jr pib_limit
pib_cut_more:
	ld hl, PVW_FLAGS
	set 0, (hl)
	xor a
	scf
	ret
pib_put:
	call proof_tokens
	call far_fm_put
	or a
	jr z, pib_stored
	cp PVW_FM_LIMIT
	jp nz, pi_error
pib_limit:
	ld hl, PVW_FLAGS
	res 0, (hl)
	ld a, (PVW_I)
	or a
	jr nz, pib_done
	ld (PVW_INSTORE), a
	jr pib_next
pib_stored:
	ld hl, PVW_STORED
	inc (hl)
	ld hl, PVW_FLAGS
	res 0, (hl)
pib_next:
	ld hl, PVW_I
	inc (hl)
	ld a, (PVW_N)
	cp (hl)
	jr nc, pib_again
pib_done:
	call proof_taken
	xor a
	ld (PVW_I), a
	ld a, PH_NODES
	jp pi_goto
pib_again:
	xor a
	scf
	ret

; PH_NODES: statement PVW_I of the store, fm_select then fm_nodes; PVW_I counts from 0 and the call after the last
; statement only goes to PH_FIT.
pi_nodes:
	ld a, (PVW_I)
	ld hl, PVW_STORED
	cp (hl)
	ld a, PH_FIT
	jp nc, pi_goto
	ld a, (PVW_I)
	call proof_fm_index
	call far_fm_select
	or a
	jp nz, pi_error
	call far_fm_nodes
	or a
	jr z, pin_next
	cp PVW_FM_LIMIT
	jp nz, pi_error
	ld a, (PVW_I)
	ld e, a
	ld d, 0
	call far_fm_trim
	or a
	jp nz, pi_error
	ld a, (PVW_I)
	ld (PVW_STORED), a
	or a
	jr nz, pin_trimmed
	ld (PVW_INSTORE), a
pin_trimmed:
	call proof_taken
	ld a, PH_FIT
	jp pi_goto
pin_next:
	ld hl, PVW_I
	inc (hl)
	xor a
	scf
	ret

pi_fit:
	ld a, (PVW_STORED)
	or a
	jr z, pi_ready
	ld a, (PVW_INDENT)
	ld e, a
	ld a, PVW_TEXT
	sub e
	ld d, a
	ld e, d
	ld b, 1
	ld a, (PVW_INSTORE)
	or a
	jr z, pi_fit_each
	ld e, PVW_WIDTH
	ld ix, (PVW_FRAME)
	ld b, 3
	bit 1, (ix + 8)
	jr z, pi_fit_each
	ld b, 255
pi_fit_each:
	call far_fm_fit_each
	or a
	jp nz, pi_error
; Falls into pi_ready, the first routine of screen_proof_ready.inc, which metacalc.z80 includes next.
pi_fit_end:
#endif

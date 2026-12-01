; The proof screen's idle routine, the goal build, the node tables and the fit (screen_proof.inc has the phases and
;   the variables).

#ifdef LIBRARY
; Each phase here answers as proof_idle does and destroys AF BC DE HL IX; the variables each writes are in
; screen_proof.inc. PH_DROP starts the build with PS_I and PS_STORED 0, PS_FLAGS 0 and PS_INSTORE 1.
pi_drop:
	call far_fm_drop
	or a
	jp nz, pi_error
	ld (PS_I), a
	ld (PS_STORED), a
	ld hl, 0
	ld (PS_TOK), hl
	ld hl, PS_FLAGS
	res 0, (hl)
	inc a
	ld (PS_INSTORE), a
	ld a, PH_BUILD
	jp pi_goto

; PH_BUILD: one pw_goal or pw_goal_more call for statement PS_I, then fm_put in the same call when it finished
; the goal. 45 sets bit 0
; of PS_FLAGS and stays; a goal finished or cut by a cap clears it. After a statement it goes on to PS_I + 1, and to
; PH_NODES after PS_I = PS_N or a cap on a subgoal.
pi_build:
	ld a, (PS_I)
	or a
	ld a, (PS_GOAL)
	jr z, pib_number
	ld a, (PS_I)
	dec a
	ld e, a
	ld d, 0
	ld hl, PS_SUBS
	add hl, de
	ld a, (hl)
pib_number:
	ld de, FM_SCRATCH
	ld bc, PS_GOAL_BUDGET
	ld hl, PS_FLAGS
	bit 0, (hl)
	jr nz, pib_more
	call far_pw_goal
	jr pib_status
pib_more:
	call far_pw_goal_more
pib_status:
	or a
	jr z, pib_put
	cp PS_ST_MORE
	jr z, pib_cut_more
	cp PS_ST_BIG
	jr z, pib_limit
	cp PS_ST_FULL
	jp nz, pi_error
	jr pib_limit
pib_cut_more:
	ld hl, PS_FLAGS
	set 0, (hl)
	xor a
	scf
	ret
pib_put:
	call proof_tokens
	call far_fm_put
	or a
	jr z, pib_stored
	cp PS_FM_LIMIT
	jp nz, pi_error
pib_limit:
	ld hl, PS_FLAGS
	res 0, (hl)
	ld a, (PS_I)
	or a
	jr nz, pib_done
	ld (PS_INSTORE), a
	jr pib_next
pib_stored:
	ld hl, PS_STORED
	inc (hl)
	ld hl, PS_FLAGS
	res 0, (hl)
pib_next:
	ld hl, PS_I
	inc (hl)
	ld a, (PS_N)
	cp (hl)
	jr nc, pib_again
pib_done:
	call proof_taken
	xor a
	ld (PS_I), a
	ld a, PH_NODES
	jp pi_goto
pib_again:
	xor a
	scf
	ret

; PH_NODES: statement PS_I of the store, fm_select then fm_nodes; PS_I counts from 0 and the call after the last
; statement only goes to PH_FIT.
pi_nodes:
	ld a, (PS_I)
	ld hl, PS_STORED
	cp (hl)
	ld a, PH_FIT
	jp nc, pi_goto
	ld a, (PS_I)
	call proof_fm_index
	call far_fm_select
	or a
	jp nz, pi_error
	call far_fm_nodes
	or a
	jr z, pin_next
	cp PS_FM_LIMIT
	jp nz, pi_error
	ld a, (PS_I)
	ld e, a
	ld d, 0
	call far_fm_trim
	or a
	jp nz, pi_error
	ld a, (PS_I)
	ld (PS_STORED), a
	or a
	jr nz, pin_trimmed
	ld (PS_INSTORE), a
pin_trimmed:
	call proof_taken
	ld a, PH_FIT
	jp pi_goto
pin_next:
	ld hl, PS_I
	inc (hl)
	xor a
	scf
	ret

pi_fit:
	ld a, (PS_STORED)
	or a
	jr z, pi_ready
	ld a, (PS_INDENT)
	ld e, a
	ld a, PS_TEXT
	sub e
	ld d, a
	ld e, d
	ld b, 1
	ld a, (PS_INSTORE)
	or a
	jr z, pi_fit_each
	ld e, PS_WIDTH
	ld ix, (PS_FRAME)
	ld b, 3
	bit 1, (ix + 8)
	jr z, pi_fit_each
	ld b, 255
pi_fit_each:
	call far_fm_fit_each
	or a
	jp nz, pi_error
#endif

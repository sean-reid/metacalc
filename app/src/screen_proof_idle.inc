; The proof screen's idle routine (screen_proof.inc has the phases and the variables).

#ifdef LIBRARY
; In: HL = the frame. Out: A and carry as scr_idle takes them: SCR_STAY with carry set while a phase is left,
; SCR_REDRAW with carry clear when the view is settled or a notice has replaced the screen, SCR_STAY with carry
; clear when nothing is pending.
proof_idle:
	ld (PS_FRAME), hl
	ld a, (PS_PHASE)
	or a
	ret z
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

; In: A = the next phase. Out: SCR_STAY with carry set.
pi_goto:
	ld (PS_PHASE), a
	xor a
	scf
	ret

; In: A = a status. Replaces the screen by the error notice.
pi_error:
	ld c, a
	ld b, NOTICE_ERROR
	jr pi_replace

; In: B = a notice's number. Replaces the screen by it.
pi_notice:
	ld c, 0
pi_replace:
	ld hl, (PS_FRAME)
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
	ld a, (PS_TC)
	inc a
	ld b, NOTICE_SYNTAX
	jr z, pi_notice
	ld ix, (PS_FRAME)
	ld l, (ix + 2)
	ld h, (ix + 3)
	ld a, (PS_TC)
	ld bc, PS_WALK_BUDGET
	ld de, FM_SCRATCH
	call far_pw_shape
	jr pi_walked
pi_walk:
	ld bc, PS_WALK_BUDGET
	ld de, FM_SCRATCH
	call far_pw_more
pi_walked:
	or a
	jr z, pi_shaped
	cp PS_ST_MORE
	jr nz, pi_refused
	ld a, PH_WALK
	jr pi_goto
pi_shaped:
	ld hl, FM_SCRATCH + 5
	ld de, PS_TOTAL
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

pi_find:
	ld ix, (PS_FRAME)
	call proof_place
	ld de, FM_SCRATCH
	call far_pw_find
	or a
	jp nz, pi_error
	ld ix, (PS_FRAME)
	ld a, (FM_SCRATCH)
	ld (PS_GOAL), a
	ld hl, (FM_SCRATCH + 1)
	ld (PS_BY), hl
	ld a, (FM_SCRATCH + 11)
	ld (PS_N), a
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
	ld a, (PS_N)
	or a
	jr z, pif_copied
	ld c, a
	ld b, 0
	ld hl, FM_SCRATCH + 16
	ld de, PS_SUBS
	ldir
	ld a, (PS_N)
	ld b, a
	ld hl, FM_SCRATCH + 47
	ld de, PS_PLACES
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
	ld a, (PS_N)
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
	ld (PS_INDENT), a
	ld ix, (PS_FRAME)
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

pi_drop:
	call far_fm_drop
	or a
	jp nz, pi_error
	ld (PS_I), a
	ld (PS_STORED), a
	ld (PS_FLAGS), a
	inc a
	ld (PS_INSTORE), a
	ld a, PH_BUILD
	jp pi_goto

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

; Settles the view the frame names, as the model's refresh and Left do, and answers a redraw.
pi_ready:
	ld b, 1
	ld a, (PS_INSTORE)
	or a
	jr z, pir_rows
	ld e, 0FFh
	call far_fm_select
	or a
	jp nz, pi_error
	ld d, PS_WIDTH
	call far_fm_rows
	or a
	jp nz, pi_error
pir_rows:
	ld a, b
	ld (PS_G), a
	ld l, b
	ld h, 0
	ld a, (PS_N)
	inc a
	ld e, a
	ld d, 0
	add hl, de
	ld (PS_VROWS), hl
	ld ix, (PS_FRAME)
	ld a, (ix + 8)
	and PS_MODE
	cp 4
	jr z, pir_keep
	cp PS_MODE
	jr z, pir_refit
	ld a, (ix + 7)
	call proof_clamp
	ld (ix + 7), a
	call proof_goal_flag
	xor a
	ld (ix + 9), a
	ld (ix + 10), a
	call proof_follow
	ld a, (ix + 8)
	and PS_MODE
	cp 8
	jr nz, pir_done
	ld a, (ix + 15)
	call proof_clamp
	ld (ix + 7), a
	call proof_follow
	jr pir_done
pir_refit:
	xor a
	ld (ix + 9), a
	ld (ix + 10), a
	call proof_follow
	jr pir_done
pir_keep:
	ld a, (ix + 7)
	call proof_clamp
	ld (ix + 7), a
	call proof_goal_or
	call proof_follow
pir_done:
	ld a, (ix + 8)
	and 0F3h
	or 4
	ld (ix + 8), a
	xor a
	ld (PS_PHASE), a
	ld a, SCR_REDRAW
	or a
	ret

; In: IX = the frame. Out: bit 0 of byte 8 set exactly when the node has no subgoal. Destroys AF.
proof_goal_flag:
	res 0, (ix + 8)
; In: IX = the frame. Out: bit 0 of byte 8 set when the node has no subgoal. Destroys AF.
proof_goal_or:
	ld a, (PS_N)
	or a
	ret nz
	set 0, (ix + 8)
	ret

; In: A = a subgoal. Out: A = the least of it and the last subgoal, 0 for none. Destroys BC.
proof_clamp:
	ld b, a
	ld a, (PS_N)
	or a
	ret z
	dec a
	cp b
	ret c
	ld a, b
	ret

; In: IX = the frame. The model's follow: unless on the goal, scrolls the least that shows the highlighted
; subgoal, then keeps the scroll within the view's rows. Destroys AF BC DE HL.
proof_follow:
	bit 0, (ix + 8)
	jr nz, pif_clamp
	ld a, (PS_G)
	ld l, a
	ld h, 0
	inc hl
	ld e, (ix + 7)
	ld d, 0
	add hl, de
	ld e, (ix + 9)
	ld d, (ix + 10)
	or a
	sbc hl, de
	jr c, pif_above
	ld bc, PS_WINDOW
	or a
	sbc hl, bc
	jr c, pif_clamp
	add hl, de
	inc hl
	jr pif_set
pif_above:
	add hl, de
pif_set:
	ld (ix + 9), l
	ld (ix + 10), h
pif_clamp:
	ld hl, (PS_VROWS)
	ld bc, PS_WINDOW
	or a
	sbc hl, bc
	jr nc, pif_least
	ld hl, 0
pif_least:
	ld e, (ix + 9)
	ld d, (ix + 10)
	or a
	sbc hl, de
	add hl, de
	ret nc
	ld (ix + 9), l
	ld (ix + 10), h
	ret

; In: IX = the frame. Out: A:HL = the node's place, from 1. Destroys C.
proof_place:
	ld l, (ix + 4)
	ld h, (ix + 5)
	ld a, (ix + 6)
	inc hl
	ld c, a
	ld a, h
	or l
	ld a, c
	ret nz
	inc a
	ret

; In: IX = the frame, whose parent is known and is not 0. Goes to the parent: the place less 1 is the parent's less 1,
; the parent is not known yet, byte 15 is the index of the node left, and the view is rebuilt as Left does. Destroys AF.
proof_left_write:
	ld a, (ix + 11)
	sub 1
	ld (ix + 4), a
	ld a, (ix + 12)
	sbc a, 0
	ld (ix + 5), a
	ld a, (ix + 13)
	sbc a, 0
	ld (ix + 6), a
	ld a, 0FFh
	ld (ix + 11), a
	ld (ix + 12), a
	ld (ix + 13), a
	ld a, (ix + 14)
	ld (ix + 15), a
	ld a, (ix + 8)
	and 0F3h
	or 8
	ld (ix + 8), a
	ret

; Sets PS_TAKEN to the statements of the store that are subgoals. Destroys AF HL.
proof_taken:
	ld hl, PS_INSTORE
	ld a, (PS_STORED)
	sub (hl)
	ld (PS_TAKEN), a
	ret

; In: A = a statement's place in fm's store, 0 the first put. Out: E = the number fm_select takes. Destroys AF.
proof_fm_index:
	ld e, 0FFh
	or a
	ret z
	dec a
	ld e, a
	ret

; Out: A = 0 with the library's CRC in APP_CRC, or the reader's status. Destroys all.
proof_crc:
	ld bc, 4
	ld de, APP_CRC
	ld hl, 4
	xor a
	jp far_lib_read

; Out: A = 0 and PS_TC the id of the constant `|-` (FFh when the library has none), found by reading the
; names of the constants in order and kept with the library's CRC; or a reader status. Destroys all.
proof_tc:
	call proof_crc
	or a
	ret nz
	ld a, (PS_TCOK)
	or a
	jr z, ptc_scan
	ld hl, APP_CRC
	ld de, PS_TCCRC
	ld b, 4
ptc_same:
	ld a, (de)
	cp (hl)
	jr nz, ptc_scan
	inc hl
	inc de
	djnz ptc_same
	xor a
	ret
ptc_scan:
	xor a
	ld (PS_TCOK), a
	ld (PS_TEMP), a
ptc_next:
	ld a, (PS_TEMP)
	ld de, FM_SCRATCH
	call far_lib_symbol_name
	or a
	ret nz
	ld a, c
	inc a
	jr nz, ptc_none
	ld a, b
	cp 2
	jr nz, ptc_step
	ld hl, (FM_SCRATCH)
	ld de, 2D7Ch
	or a
	sbc hl, de
	jr z, ptc_found
ptc_step:
	ld hl, PS_TEMP
	inc (hl)
	jr ptc_next
ptc_found:
	ld a, (PS_TEMP)
	jr ptc_keep
ptc_none:
	ld a, 0FFh
ptc_keep:
	ld (PS_TC), a
	ld hl, APP_CRC
	ld de, PS_TCCRC
	ld bc, 4
	ldir
	ld a, 1
	ld (PS_TCOK), a
	xor a
	ret
#endif

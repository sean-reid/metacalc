; The proof screen's idle routine, the settling of the view, and the helpers all the phases share (screen_proof.inc
;   has the phases and the variables).

#ifdef LIBRARY
; Settles the view the frame names, as the model's refresh and Left do: sets PVW_G (the rows fm_rows gives the goal,
;   1 when it
; is no statement of the store), PVW_VROWS, the selected subgoal, the goal flag, the scroll, and the mode in byte 8
;   to 1
; (settled), sets PVW_PHASE to PH_READY and answers SCR_REDRAW with carry clear. Destroys AF BC DE HL IX.
#if pi_fit_end != $
 .error "pi_ready must follow pi_fit: pi_fit falls into it"
#endif
pi_ready:
	ld b, 1
	ld a, (PVW_INSTORE)
	or a
	jr z, pir_rows
	ld e, 0FFh
	call far_fm_select
	or a
	jp nz, pi_error
	ld d, PVW_WIDTH
	call far_fm_rows
	or a
	jp nz, pi_error
pir_rows:
	ld a, b
	ld (PVW_G), a
	ld l, b
	ld h, 0
	ld a, (PVW_N)
	inc a
	ld e, a
	ld d, 0
	add hl, de
	ld (PVW_VROWS), hl
	ld ix, (PVW_FRAME)
	ld a, (ix + 8)
	and PVW_MODE
	cp 4
	jr z, pir_keep
	cp PVW_MODE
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
	and PVW_MODE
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
	ld (PVW_PHASE), a
	ld hl, PVW_FLAGS
	res 1, (hl)
	ld a, SCR_REDRAW
	or a
	ret

; Starts the busy account over for an open a key started or an F1 refit: PVW_COST is 0, neither the pending frame
; nor the mark is shown. Out: HL = PVW_FLAGS. Destroys HL.
proof_account:
	ld hl, 0
	ld (PVW_COST), hl
	ld hl, PVW_FLAGS
	res 1, (hl)
	res 2, (hl)
	ret

; In: IX = the frame. Out: bit 0 of byte 8 set exactly when the node has no subgoal. Destroys AF.
proof_goal_flag:
	res 0, (ix + 8)
; In: IX = the frame. Out: bit 0 of byte 8 set when the node has no subgoal. Destroys AF.
proof_goal_or:
	ld a, (PVW_N)
	or a
	ret nz
	set 0, (ix + 8)
	ret

; In: A = a subgoal. Out: A = the least of it and the last subgoal, 0 for none. Destroys BC.
proof_clamp:
	ld b, a
	ld a, (PVW_N)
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
	ld a, (PVW_G)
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
	ld bc, PVW_WINDOW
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
	ld hl, (PVW_VROWS)
	ld bc, PVW_WINDOW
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
; the parent is not known yet, byte 15 is the index of the node left, and the view is rebuilt as Left does.
;   Destroys AF.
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

; Sets PVW_TAKEN to the statements of the store that are subgoals. Destroys AF HL.
proof_taken:
	ld hl, PVW_INSTORE
	ld a, (PVW_STORED)
	sub (hl)
	ld (PVW_TAKEN), a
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

; Out: A = 0 and PVW_TC the id of the constant `|-` (FFh when the library has none, which includes a library with
; no variable to stop the scan: the reader's index status after the last constant), found by reading the names of the
; constants in order and kept with the library's CRC; or a reader status. Destroys all.
proof_tc:
	call proof_crc
	or a
	ret nz
	ld a, (PVW_TCOK)
	or a
	jr z, ptc_scan
	ld hl, APP_CRC
	ld de, PVW_TCCRC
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
	ld (PVW_TCOK), a
	ld (PVW_TEMP), a
ptc_next:
	ld a, (PVW_TEMP)
	ld de, FM_SCRATCH
	call far_lib_symbol_name
	cp LIB_ERR_INDEX
	jr z, ptc_none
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
	ld hl, PVW_TEMP
	inc (hl)
	jr ptc_next
ptc_found:
	ld a, (PVW_TEMP)
	jr ptc_keep
ptc_none:
	ld a, 0FFh
ptc_keep:
	ld (PVW_TC), a
	ld hl, APP_CRC
	ld de, PVW_TCCRC
	ld bc, 4
	ldir
	ld a, 1
	ld (PVW_TCOK), a
	xor a
	ret
#endif

; The theorem screen's partial draws (screen_theorem.inc has the rule). theorem_draw sends here when scr_patch is not 0, with
; the frame's five bytes already in TV_S to TV_FOLLOWING and TV_OLD as the key left it. Both cases leave the canvas as the
; full draw would and answer 0. In the cursor's case a status from fm_select, fm_cursor or fm_pass stores 0 in scr_patch
; and draws everything from the clear; the body's case reads no status and never falls back.
; THM_PATCH_CURSOR: the old cursor comes off and the new one goes on, each statement with a row in the window, by fm_pass
;   with the cursor set for any node but 0; for node 0 the old marker is flipped off (far_ui_invert, 2 by 7 pixels) and the
;   new one set (far_ui_marker), each only when the statement's first row is a content row, text rows 1 to 6; the blit sends
;   the rows the pieces were drawn on.
; THM_PATCH_BODY: text rows 1 to 6 are cleared and every statement drawn; the title and the keys stay.
; Every routine here may destroy AF BC DE HL and IX.

#ifdef LIBRARY
; In: A = scr_patch.
theorem_part:
	push af
	ld hl, theorem_block
	ld bc, THEOREM_BLOCK_SIZE
	call app_stage_block
	pop af
	cp THM_PATCH_BODY
	jr z, tpt_body
	ld hl, TV_OLD
	ld a, (hl)
	inc hl
	ld b, (hl)
	ld c, 0
	call tpt_side
	jr nz, tpt_again
	ld a, (TV_N)
	ld b, a
	ld a, (TV_S)
	ld c, 1
	call tpt_side
	jr nz, tpt_again
	xor a
	ret
tpt_again:
	xor a
	ld (scr_patch), a
	jp td_full
tpt_body:
	ld a, 1
	ld b, THM_ROWS
	call far_ui_clear_rows
	xor a
	ld (TV_I), a
tpt_next:
	call theorem_statement
	ld hl, TV_I
	inc (hl)
	ld a, (TV_NHYPS)
	cp (hl)
	jr nc, tpt_next
	xor a
	ret

; In: A = a statement, B = its node, C = 0 for the old cursor and not 0 for the new one. Out: Z, or NZ for a status that
; sends the draw to the full one. A statement with no row in the window is left alone.
tpt_side:
	ld (TV_I), a
	push bc
	call theorem_seat
	pop bc
	jr z, tpt_seated
	jr c, tpt_none
	ret
tpt_seated:
	ld a, b
	or a
	jr z, tpt_marker
	call far_fm_cursor
	ret nz
	ld a, (TV_I)
	call theorem_width
	ld a, (TV_X)
	ld e, a
	ld hl, (TV_ROW)
	ld bc, (1 << 8) | (THM_ROWS + 1)
	jp far_fm_pass
tpt_marker:
	call theorem_in_window
	jr nz, tpt_none
	ld a, c
	or a
	ld a, (TV_ROW)
	jr nz, tpt_set
	add a, a
	add a, a
	add a, a
	inc a
	ld c, a
	ld b, 0
	ld de, (2 << 8) | 7
	call far_ui_invert
tpt_none:
	xor a
	ret
tpt_set:
	call far_ui_marker
	xor a
	ret
#endif

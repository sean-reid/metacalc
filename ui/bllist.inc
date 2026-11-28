; The list of the runs of the mask in A, for ui_blit's partial path: at UI_VARS, four bytes a run,
; the row command, the block count plus 1, and the 16 bit step. HL leaves at the first run's start.
; Entered by a jump from ui_blit, and leaves by a jump to bl_last and then to bl_modes.
ui_blit_list:
	ld c,a
	ld hl,UI_FRAME
	ld de,UI_ROW*UI_STRIDE
	ld a,$80
bl_head:
	srl c
	jr c,bl_first
	add a,8
	add hl,de
	jr bl_head
bl_first:
	ld (ui_kb+1),hl
	ld de,UI_VARS
bl_new:
	ld (de),a
	inc de
	ld b,a
bl_len:
	add a,8
	srl c
	jr c,bl_len
	ld l,a
	sub b
	rrca
	rrca
	rrca
	inc a
	ld (de),a
	inc de
	inc c
	dec c
	jp z,bl_last
	ld a,l
bl_gap:
	add a,8
	srl c
	jr nc,bl_gap
	ld b,a
	sub l
	ld l,a
	add a,a
	add a,l
	ld l,a
	ld h,0
	add hl,hl
	add hl,hl
	ld a,l
	ld (de),a
	inc de
	ld a,h
	ld (de),a
	inc de
	ld a,b
	jr bl_new
ui_blit_list_end:

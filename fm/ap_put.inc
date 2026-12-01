; Sits in the padding of the head of the one byte form block ui_tv0 (ui/jumpblocks.inc).

; in: HL = a record, A = the token's width, C = its flags. Writes the width, the gap after the previous
; shown token and the flags. out: HL = the next record. Keeps B. Destroys AF DE.
ap_put:
	inc hl
	ld (hl),a
	ld a,(fv_prev)
	ld d,a
	call fm_gap
	ld a,c
	and $0F
	ld (fv_prev),a
	inc hl
	ld (hl),e
	inc hl
	ld (hl),c
	inc hl
	ret

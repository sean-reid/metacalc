; Sits in the padding of the tail of the ui_tcol page (ui/tables.inc).

; The line just started, number fv_line - 1: fv_show says whether it is inside the window and
; fv_rowb is its text row. out: carry when it and every later line is below the window. Keeps
; every register but AF.
fy_window:
	push hl
	push de
	push bc
	ld a,(fv_line)
	dec a
	ld e,a
	ld d,0
	ld hl,(fv_row)
	add hl,de
	ld a,(fv_hi)
	ld e,a
	push hl
	or a
	sbc hl,de
	pop hl
	jp m,fw_before_end
	xor a
	ld (fv_show),a
	scf
	jr fw_done
fw_before_end:
	ld a,(fv_lo)
	ld e,a
	push hl
	or a
	sbc hl,de
	pop hl
	ld a,0
	jp m,fw_set
	ld a,l
	ld (fv_rowb),a
	ld a,1
fw_set:
	ld (fv_show),a
	or a
fw_done:
	pop bc
	pop de
	pop hl
	ret

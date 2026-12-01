; Sits in the padding of the tail of the ui_tfit page (ui/tables.inc).

; tf_runb   in:  HL = the end of a string, DE = budget
;           out: HL = the start of the longest tail that fits
;           destroys AF BC DE
tf_runb:
	dec hl
	ld a,(hl)
	push hl
	GLYPH_ADV
	pop hl
	ld c,a
	ld a,e
	sub c
	ld e,a
	jr nc,tf_runb
	dec d
	jr z,tf_runb
	inc hl
	ret

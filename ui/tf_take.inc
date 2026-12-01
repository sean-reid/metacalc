; Sits in the padding of the tail of the two byte form block ui_tv3 (ui/jumpblocks.inc).

; tf_take   in:  A = a glyph code, not 0, DE = a budget in pixels
;           out: A = its advance; DE less that and carry clear, or DE kept and carry set when
;                the advance is more
;           keeps HL BC, destroys F
tf_take:
	push hl
	push bc
	GLYPH_ADV
	ld c,a
	ld b,0
	ex de,hl
	or a
	sbc hl,bc
	jr nc,fit_tk_ok
	add hl,bc
fit_tk_ok:
	ex de,hl
	pop bc
	pop hl
	ret

; Sits in the padding of the head of the two byte form block ui_tv1 (ui/jumpblocks.inc).

; tf_run   in:  HL = string, DE = budget up to 256
;          out: carry set when it ran to a 0 or a space: HL there, DE what is left; carry clear
;               when a glyph did not fit: HL at it, DE what was left before it
;          destroys AF BC
tf_run:
	ld a,(hl)
	cp TF_WORDEND
	ret c
	push hl
	GLYPH_ADV
	pop hl
	ld c,a
	ld a,e
	sub c
	ld e,a
	jr nc,fit_tr_ok
	dec d
	jr nz,fit_tr_fail
fit_tr_ok:
	inc hl
	jr tf_run
fit_tr_fail:
	inc d
	ld a,e
	add a,c
	ld e,a
	or a
	ret

; tf_run_text   as tf_run, but only a 0 ends it
tf_run_text:
	ld a,(hl)
	or a
	scf
	ret z
	push hl
	GLYPH_ADV
	pop hl
	ld c,a
	ld a,e
	sub c
	ld e,a
	jr nc,fit_trt_ok
	dec d
	jr nz,fit_tr_fail
fit_trt_ok:
	inc hl
	jr tf_run_text

; Sits in the padding of the head of the two byte form block ui_tv2 (ui/jumpblocks.inc).

; tf_skip   in: HL = a string; out: HL = its first code that is not a space; destroys AF
tf_skip:
	ld a,(hl)
	dec a
	ret nz
	inc hl
	jr tf_skip

; tf_line   in:  HL = where the line starts, C = width
;           out: HL = the end of the last word on the line, B = the bytes the line takes without
;                its 0, 0 when no word is left; keeps C
;           destroys AF DE
tf_line:
	push hl
	ld e,c
	ld d,0
	inc de
	push de
	ld b,0
fit_tn_next:
	call tf_skip
	ld a,(hl)
	or a
	jr z,fit_tn_end
	call tf_word
	ex (sp),hl
	or a
	sbc hl,de
	jr nc,fit_tn_fit
	inc b
	dec b
	jr nz,fit_tn_end
	ld hl,0
	jr fit_tn_take
fit_tn_fit:
	ld de,TF_SPACE_ADV
	or a
	sbc hl,de
	jr nc,fit_tn_take
	ld hl,0
fit_tn_take:
	ld e,a
	ld a,b
	or a
	jr z,fit_tn_add
	inc a
fit_tn_add:
	add a,e
	ld b,a
	pop de
	pop af
	push de
	push hl
	ex de,hl
	jr fit_tn_next
fit_tn_end:
	pop af
	pop hl
	ret

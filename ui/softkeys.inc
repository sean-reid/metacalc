; ui_soft_keys   in:  HL = five little endian pointers to label strings encoded for the key font
;                     table ui_key_font, not the main one; an empty string leaves its key blank
;                a label is centred in its key's box on row 7, rounding the left margin up,
;                and the box is inverted below the row's top scanline; a label wider than its box is not handled;
;                marks row 7 when any label is not empty, else nothing
;                destroys AF BC DE HL
ui_soft_keys:
	ld de,(ui_fontp)
	push de
	ld de,ui_key_font-SLOT
	ld (ui_fontp),de
	ld (ui_kp),hl
	ld hl,sk_boxes
	ld (ui_kb),hl
	ld a,5
	ld (ui_kn),a
sk_next:
	ld hl,(ui_kp)
	ld e,(hl)
	inc hl
	ld d,(hl)
	inc hl
	ld (ui_kp),hl
	ld a,(de)
	or a
	jr z,sk_skip
	ex de,hl
	push hl
	call ui_text_width
	ld d,l
	ld hl,(ui_kb)
	ld b,(hl)
	inc hl
	ld c,(hl)
	ld a,c
	sub b
	sub d
	inc a
	srl a
	add a,b
	ld e,a
	ld d,0
	pop hl
	ld b,UI_SOFT_ROW
	call ui_text
	ld hl,(ui_kb)
	inc hl
	inc hl
	call sk_flip
sk_skip:
	ld hl,(ui_kb)
	ld de,SK_RECORD
	add hl,de
	ld (ui_kb),hl
	ld hl,ui_kn
	dec (hl)
	jr nz,sk_next
	pop hl
	ld (ui_fontp),hl
	ret

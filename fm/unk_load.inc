; An unknown in a put statement: the load of a token byte FFh, and the glyph codes of "?N".

; ld_statement's path for a token byte past the symbols, jumped to with A = the byte. FFh in a put
; statement is the unknown whose number is the byte at IX, the trailer fm_put's caller wrote after the
; tree, and IX moves on one. Its record is the number, the width of "?N", the gap as for a variable
; and FM_UNK_FLAGS. Any other byte, FFh in a statement of a library, a number FFh and a trailer past the
; tree store end the load as lt_bad and lt_limit do. Pushes 6 bytes besides
; what ui_text_width pushes, interrupts as the session leaves them.
lt_unk:
	cp $FF
	jp nz,lt_bad
	ld a,(fv_nw)
	add a,a
	add a,a
	add a,a
	add a,6
	ld l,a
	ld h,FM_HDR>>8
	ld a,(hl)
	cp FM_PUT_TREE
	jp nz,lt_bad
	push ix
	pop hl
	ld a,h
	cp (FM_TREES+FM_TREES_SIZE)>>8
	jp nc,lt_limit
	ld a,(hl)
	inc hl
	push hl
	pop ix
	inc a
	jp z,lt_bad
	dec a
	ld (fv_id),a
	call un_width
	ld b,a
	ld a,(fv_prev)
	ld d,a
	ld c,FM_PAD_VAR
	ld a,c
	ld (fv_prev),a
	call fm_gap
	ld hl,(fv_tokp)
	ld a,(fv_id)
	ld (hl),a
	inc hl
	ld (hl),b
	inc hl
	ld (hl),e
	inc hl
	ld (hl),FM_UNK_FLAGS
	inc hl
	ld (fv_tokp),hl
	jp lt_next

; in: A = a number 0 to 254. out: A = the width in pixels ui_text_width gives "?" and the number's digits,
; built in fv_ub. Destroys BC DE HL. Pushes 4 bytes besides what ui_text_width pushes.
un_width:
	ld hl,fv_ub
	call un_codes
	ld (hl),0
	ld hl,fv_ub
	call ui_text_width
	ld a,l
	ret

; in: A = a number 0 to 254, HL = where to write. out: HL past the glyph codes of "?" and the number's
; decimal digits, with no leading zero. Destroys AF BC DE. Pushes 2 bytes.
un_codes:
	ld (hl),UI_FONT_CH_3F
	inc hl
	ld c,0
	ld b,100
	call un_digit
	ld b,10
	call un_digit
	add a,UI_FONT_CH_30
	ld (hl),a
	inc hl
	ret

; in: A = what is left of the number, B = 100 or 10, C = nonzero once a digit is written, HL = where to
; write. out: A = A mod B, the digit's code written when it or an earlier one is not 0, C = 1 then.
; Destroys DE. Pushes nothing.
un_digit:
	ld d,$FF
un_sub:
	inc d
	sub b
	jr nc,un_sub
	add a,b
	ld e,a
	ld a,d
	or c
	ld a,e
	ret z
	ld c,1
	ld a,d
	add a,UI_FONT_CH_30
	ld (hl),a
	inc hl
	ld a,e
	ret

; Sits in the padding of the tail of the two byte form block ui_tv2 (ui/jumpblocks.inc).
; Holds fm_codes and lt_limit.

; in: A = a symbol id below fv_nsyms. out: HL = the symbol's glyph codes, with a 0 written after
; them over the byte that was there; fm_restore puts that byte back. Destroys AF BC DE.
fm_codes:
	ld l,a
	ld h,0
	add hl,hl
	ld de,FM_GLYPHS+3
	add hl,de
	ld e,(hl)
	inc hl
	ld d,(hl)
	ld hl,FM_GLYPHS+1
	add hl,de
	ld c,(hl)
	inc hl
	push hl
	ld b,0
	add hl,bc
	ld a,(hl)
	ld (fv_byte),a
	ld (hl),b
	ld (fv_end),hl
	pop hl
	ret

lt_limit:
	ld a,FM_ERR_LIMIT
	or a
	ret

; Sits in the padding of the head of the one byte form block ui_tw4 (ui/jumpblocks.inc).

; in: DE = an entry's offset in the section. out: Z when the whole entry lies inside the copy and
; its flags are below 16. Destroys AF BC DE HL.
op_entry_ok:
	ld hl,FM_GLYPHS
	add hl,de
	jr c,oe_bad
	push hl
	ld hl,(fv_glen)
	ld de,FM_GLYPHS
	add hl,de
	ex de,hl
	pop hl
	ld bc,2
	add hl,bc
	jr c,oe_bad
	push hl
	or a
	sbc hl,de
	pop hl
	jr c,oe_head
	jr nz,oe_bad
oe_head:
	dec hl
	ld c,(hl)
	ld a,c
	or a
	jr z,oe_bad
	cp 129
	jr nc,oe_bad
	dec hl
	ld a,(hl)
	and $F0
	jr nz,oe_bad
	inc hl
	inc hl
	ld b,0
	push hl
	add hl,bc
	or a
	sbc hl,de
	pop hl
	jr c,oe_codes
	jr nz,oe_bad
oe_codes:
	ld b,c
oe_scan:
	ld a,(hl)
	inc hl
	or a
	jr z,oe_bad
	djnz oe_scan
oe_ok:
	xor a
	ret
oe_bad:
	ld a,1
	or a
	ret

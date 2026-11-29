; Bars: the soft keys.

; Flips a key's box from its record, HL = the record past its two x bytes: seven scanlines, with
; one or two whole bytes between the edge bytes. Destroys AF BC DE HL.
#macro FLIP3
	ld a,(hl)
	xor c
	ld (hl),a
	inc hl
	ld a,(hl)
	cpl
	ld (hl),a
	inc hl
	ld a,(hl)
	xor b
	ld (hl),a
	add hl,de
#endmacro
#macro FLIP4
	ld a,(hl)
	xor c
	ld (hl),a
	inc hl
	ld a,(hl)
	cpl
	ld (hl),a
	inc hl
	ld a,(hl)
	cpl
	ld (hl),a
	inc hl
	ld a,(hl)
	xor b
	ld (hl),a
	add hl,de
#endmacro
sk_flip:
	ld e,(hl)
	inc hl
	ld d,(hl)
	inc hl
	ld c,(hl)
	inc hl
	ld a,(hl)
	inc hl
	ld b,(hl)
	ex de,hl
	dec a
	jr nz,sk_flip4
	ld de,UI_STRIDE-2
	FLIP3
	FLIP3
	FLIP3
	FLIP3
	FLIP3
	FLIP3
	FLIP3
	ret
sk_flip4:
	ld de,UI_STRIDE-3
	FLIP4
	FLIP4
	FLIP4
	FLIP4
	FLIP4
	FLIP4
	FLIP4
	ret

; A key box record: its first and last column, the address of its top left byte in the frame
; (the second scanline of the soft key row, which leaves the first one clear),
; the mask of the first byte, the number of whole bytes between, and the mask of the last. The
; box is inverted up to the column before its last.
SK_RECORD               .equ 7
#macro BOX(a,b)
#if (((b-1)>>3)-(a>>3)-1) < 1
 .error "a soft key box must span one or two whole bytes between its edge bytes"
#endif
#if (((b-1)>>3)-(a>>3)-1) > 2
 .error "a soft key box must span one or two whole bytes between its edge bytes"
#endif
	.db a,b
	.dw UI_FRAME+((UI_SOFT_ROW*UI_ROW+1)*UI_STRIDE)+(a>>3)
	.db $FF>>(a&7),((b-1)>>3)-(a>>3)-1,($FF<<(7-((b-1)&7)))&$FF
#endmacro
sk_boxes:
	BOX((UI_WIDTH*0+2)/5,(UI_WIDTH*1+2)/5-1)
	BOX((UI_WIDTH*1+2)/5,(UI_WIDTH*2+2)/5-1)
	BOX((UI_WIDTH*2+2)/5,(UI_WIDTH*3+2)/5-1)
	BOX((UI_WIDTH*3+2)/5,(UI_WIDTH*4+2)/5-1)
	BOX((UI_WIDTH*4+2)/5,(UI_WIDTH*5+2)/5-1)

; Text: width and drawing of strings of glyph codes. Strings, the font table and the codes are
; described by mcglyph's z80 module.

; ui_set_font    in:  HL = a font table, as mcglyph z80 writes it
;                 every routine below reads its glyphs from the table set last
;                 destroys AF DE HL
ui_set_font:
	ld de,-SLOT
	add hl,de
	ld (ui_fontp),hl
	ret

; GLYPH_ADV   in:  A = a glyph code, not 0
;             out: A = pixels the glyph advances: its width and the blank column after it
;             destroys F BC HL; ui_text_width and ui/fit.inc expand it
#macro GLYPH_ADV
	ld l,a
	ld h,ui_toff>>8
	ld c,(hl)
	inc h
	ld b,(hl)
	ld hl,(ui_fontp)
	add hl,bc
	ld a,(hl)
	and $7F
	inc a
#endmacro

; ui_text_width   in:  HL = string
;                 out: HL = width in pixels
;                 destroys AF BC DE
ui_text_width:
	ld de,0
tw_loop:
	ld a,(hl)
	inc hl
	or a
	jr z,tw_done
	push hl
	GLYPH_ADV
	pop hl
	add a,e
	ld e,a
	jr nc,tw_loop
	inc d
	jr tw_loop
tw_done:
	ex de,hl
	ld a,h
	or l
	ret z
	dec hl
	ret

; ui_text_right     in:  HL = string, B = row
;                   out: DE = x after the string
;                   draws it ending at column 94, from 0 when it is wider, marking row B as ui_text does
;                   destroys AF BC HL
ui_text_right:
	push hl
	push bc
	call ui_text_width
	ld de,UI_WIDTH-UI_MARGIN
	ex de,hl
	or a
	sbc hl,de
	jr nc,tr_x
	ld hl,0
tr_x:
	ex de,hl
	pop bc
	pop hl
	jr ui_text

; ui_text_centered  in:  HL = string, B = row
;                   out: DE = x after the string
;                   starts at (96 - width) / 2, or 0 when it is wider, marking row B as ui_text does
;                   destroys AF BC HL
ui_text_centered:
	push hl
	push bc
	call ui_text_width
	ld de,UI_WIDTH
	ex de,hl
	or a
	sbc hl,de
	jr nc,tc_x
	ld hl,0
tc_x:
	srl h
	rr l
	ex de,hl
	pop bc
	pop hl

; ui_text   in:  HL = string, DE = x in pixels, B = text row 0 to 7; a row of 8 or more draws
;           nothing
;           out: DE = x after the last glyph, DE = x for an empty string
;           ORs the glyphs into the frame, one blank column between them, and drops pixels
;           right of column 95. Marks row B in ui_dirty for a non-empty string and a row below 8,
;           also when every pixel falls right of column 95; marks nothing for an empty string or a
;           row of 8 or more. Destroys AF BC HL.
ui_text:
	ld a,(hl)
	or a
	ret z
	ld a,b
	cp UI_TEXT_ROWS
	jp nc,ut_off
	add a,a
	add a,a
	or ut_rows&$FF ; ut_rows is 32 byte aligned, so the offset only sets low bits
	ld c,a
	ld b,ut_rows>>8
	ld a,(bc)
	ld (ui_rowbase),a
	inc c
	ld a,(bc)
	ld (ui_rowbase+1),a
	inc c
	ld a,(bc)
	ld b,a
	ld a,(ui_dirty)
	or b
	ld (ui_dirty),a
	ld a,d
	or a
	jp nz,ut_tail
	ld a,e
	cp UI_WIDTH
	jp nc,ut_tail
	jp ut_loop

ut_clip:
	ld e,a
	ld d,0
ut_tail:
	ld a,(hl)
	or a
	jr z,ut_last
	push de
	call ui_text_width
	pop de
	add hl,de
	ex de,hl
	ret
ut_end:
	ld d,0
ut_last:
	dec de
	ret
ut_odd:
	or a
	jr z,ut_end
	push hl
	ld hl,(ui_fontp)
	ld bc,SLOT
	add hl,bc
	ld c,(hl)
	pop hl
	ld a,e
	add a,c
	inc a
	cp UI_WIDTH
	jr nc,ut_clip
	jr ut_loop
; The loop runs with HL = the next glyph code, A = its x, below column 96. The string pointer
; and the x after the glyph wait on the stack while its rows are drawn.
ut_after:
	pop af
	pop hl
	cp UI_WIDTH
	jr nc,ut_clip
ut_loop:
	ld e,a
	ld a,(hl)
	inc hl
	cp SPACE_CODE+1
	jr c,ut_odd
	push hl
	ld l,a
	ld h,ui_toff>>8
	ld c,(hl)
	inc h
	ld b,(hl)
	ld hl,(ui_fontp)
	add hl,bc
	ld c,(hl)
	inc hl
	bit 7,c
	jr nz,ut_tall
	ex de,hl
	ld a,l
	add a,c
	inc a
	push af
	ld h,ui_tfit>>8
	ld a,(hl)
	cp c
	jr c,ut_two
	inc h
	ld b,(hl)
	ld c,$80
ut_go:
	push bc
	inc h
	ld c,(hl)
	ld b,0
	ld hl,(ui_rowbase)
	add hl,bc
	ret
ut_two:
	ld a,c
	cp 9
	jr nc,ut_back
	ld a,l
	cp 88
	jr nc,ut_back
	inc h
	ld a,(hl)
	add a,8
	ld b,a
	ld c,$80
	jr ut_go
ut_back:
	ex de,hl
	jr ut_slow
ut_tall:
	res 7,c
	ex de,hl
	ld a,l
	add a,c
	inc a
	push af
	ld h,ui_tfit>>8
	ld a,(hl)
	cp c
	jr c,ut_two_tall
	inc h
	ld b,(hl)
	ld c,0
	jr ut_go
ut_two_tall:
	ld a,c
	cp 9
	jr nc,ut_back
	ld a,l
	cp 88
	jr nc,ut_back
	inc h
	ld a,(hl)
	add a,8
	ld b,a
	ld c,0
	jr ut_go

; A row below the frame draws nothing and still returns the x after the string.
ut_off:
	push de
	call ui_text_width
	pop de
	add hl,de
	ex de,hl
	ret

; A glyph that is nine wide or spills out of the last byte of a row, HL = its rows, E = x,
; C = width: shifts each row as a 16 bit value and leaves the second byte alone in the last
; column.
ut_slow:
	ld (ui_src),hl
	ld a,c
	cp 9
	sbc a,a
	ld (ui_narrow),a
	ld a,e
	and 7
	ld (ui_shift),a
	ld a,e
	rrca
	rrca
	rrca
	and $1F
	ld (ui_col),a
	ld c,a
	ld b,0
	ld hl,(ui_rowbase)
	add hl,bc
	ld (ui_dst),hl
	ld a,7
	ld (ui_cnt),a
us_row:
	ld hl,(ui_src)
	ld d,(hl)
	ld e,0
	ld a,(ui_narrow)
	or a
	jr nz,us_second
	ld bc,8
	add hl,bc
	ld e,(hl)
us_second:
	ld hl,(ui_src)
	inc hl
	ld (ui_src),hl
	ld a,(ui_shift)
	or a
	jr z,us_ready
	ld b,a
us_shift:
	srl d
	rr e
	djnz us_shift
us_ready:
	ld hl,(ui_dst)
	ld a,(hl)
	or d
	ld (hl),a
	ld a,(ui_col)
	cp UI_STRIDE-1
	jr z,us_next
	inc hl
	ld a,(hl)
	or e
	ld (hl),a
us_next:
	ld hl,(ui_dst)
	ld bc,UI_STRIDE
	add hl,bc
	ld (ui_dst),hl
	ld hl,ui_cnt
	dec (hl)
	jr nz,us_row
	jp ut_after

; One glyph of up to eight columns shifted right by s bits. DE = glyph rows, HL = first byte in
; the frame, B = 0. The ui_v entries draw rows 0 to 4 and end in a jump to ut_after; the ui_tv
; entries draw rows 5 and 6 first, for a glyph with a pixel there, then the same five rows. The
; ONE forms are for a glyph that ends inside the first byte, whose rotated-out bits are blank.
; Each form of each shift sits in a 256 byte block of ui_vblk with its ui_tv entry at offset 0 and
; its ui_v entry at offset 80h: blocks 0 to 7 are the ONE forms by shift, blocks 9 to 15 the two
; byte forms of shifts 1 to 7.
#macro ROW(s)
#if s == 0
	ld a,(de)
	inc de
	or (hl)
	ld (hl),a
	add hl,bc
#else
	ld a,(de)
	inc de
#if s < 5
	.fill s,$0F
#else
	.fill 8-s,$07
#endif
	ld c,a
	and $FF>>s
	or (hl)
	ld (hl),a
	inc hl
	ld a,c
	and ($FF<<(8-s))&$FF
	or (hl)
	ld (hl),a
	ld c,UI_STRIDE-1
	add hl,bc
#endif
#endmacro
#macro ROW1(s)
	ld a,(de)
	inc de
#if s < 5
	.fill s,$0F
#else
	.fill 8-s,$07
#endif
	or (hl)
	ld (hl),a
	add hl,bc
#endmacro
#macro TALL_IN
	ld c,5*UI_STRIDE
	add hl,bc
	ex de,hl
	ld c,5
	add hl,bc
	ex de,hl
#endmacro
#macro TALL_OUT
	ld bc,-7*UI_STRIDE
	add hl,bc
	ex de,hl
	ld bc,-7
	add hl,bc
	ex de,hl
	ld bc,UI_STRIDE
#endmacro
#macro TAIL(s)
#if s == 0
	ld c,UI_STRIDE
#endif
	ROW(s)
	ROW(s)
	ROW(s)
	ROW(s)
	ROW(s)
	jp ut_after
#endmacro
#macro TAIL1(s)
	ld c,UI_STRIDE
	ROW1(s)
	ROW1(s)
	ROW1(s)
	ROW1(s)
	ROW1(s)
	jp ut_after
#endmacro
#macro HEAD(s)
	TALL_IN
#if s == 0
	ld c,UI_STRIDE
#endif
	ROW(s)
	ROW(s)
	TALL_OUT
#endmacro
#macro HEAD1(s)
	TALL_IN
	ld c,UI_STRIDE
	ROW1(s)
	ROW1(s)
	TALL_OUT
#endmacro
#include "jumpblocks.inc"
#include "tables.inc"

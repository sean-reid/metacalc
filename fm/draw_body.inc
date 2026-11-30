; Sits in the padding of the head of the one byte form block ui_tw7 (ui/jumpblocks.inc).
; Holds draw_body and ly_scan.

; in: HL = the text row of the first line, signed, from -16384 to 16383; D = width in pixels,
; E = x of the first column, B = the window's first text row, C = one past its last
draw_body:
	call fm_need
	jp nz,fm_fail
	ld a,d
	ld (fv_limit),a
	ld a,e
	ld (fv_x0),a
	ld (fv_row),hl
	ld a,b
	ld (fv_lo),a
	ld a,c
	ld (fv_hi),a
	call fo_fresh
	ld a,1
	ld (fv_draw),a
	xor a
	ld (fv_cc),a
	ld a,(fv_curn)
	inc a
	call nz,cu_prepare
	call fm_lay
	xor a
	ld b,a
	jp fm_leave

; Moves HL' and B' past the next line's tokens. A first token wider than the width leaves no
; column, and every later token needs at least its gap of 1.
ly_scan:
	exx
	inc hl
	ld a,(fv_limit)
	sub (hl)
	jr nc,sn_room
	xor a
sn_room:
	ld c,a
	inc hl
	inc hl
	inc hl
	dec b
sn_loop:
	ld a,b
	or a
	jr z,sn_done
	inc hl
	ld a,(hl)
	inc hl
	add a,(hl)
	jr c,sn_break
	ld e,a
	ld a,c
	sub e
	jr c,sn_break
	ld c,a
	inc hl
	inc hl
	dec b
	jr sn_loop
sn_break:
	dec hl
	dec hl
sn_done:
	exx
	ret

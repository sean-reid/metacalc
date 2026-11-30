; Sits in the padding of the tail of the one byte form block ui_tw5 (ui/jumpblocks.inc).
; Holds fm_lay, lt_bad and lt_failed.

; Breaks the tokens into lines and draws the ones on a visible line when fv_draw is set, and with
; fv_cc set inverts the cursor's pieces on each line it draws (cursor.inc). A token
; goes on the current line when the line's width, its gap and its own width fit the width, else it
; starts a line. The shadow registers hold the walk through the records: HL' the next token's
; record, B' the tokens left, C' the columns left on the line. ui_text and the window code leave
; them alone.
fm_lay:
	xor a
	ld (fv_line),a
	ld (fv_show),a
	ld a,(fv_count)
	or a
	ret z
	exx
	ld b,a
	ld hl,(fv_tok)
	exx
ly_line:
	ld hl,fv_line
	inc (hl)
	ld a,(fv_draw)
	or a
	jr z,ly_skip
	call fy_window
	ret c
	ld a,(fv_show)
	or a
	jr z,ly_skip
	ld a,(fv_cc)
	or a
	jr nz,ly_cursor
	call ly_draw
	jr ly_more
ly_cursor:
	exx
	ld (fv_cptr),hl
	ld a,(fv_count)
	sub b
	ld (fv_cs),a
	exx
	call ly_draw
	call cu_end
	jr ly_more
ly_skip:
	call ly_scan
ly_more:
	exx
	ld a,b
	exx
	or a
	jr nz,ly_line
	ret

lt_bad:
	ld a,FM_ERR_BAD
lt_failed:
	or a
	ret

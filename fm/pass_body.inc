; The cursor pass, which fm/fm.z80 includes last: fm_pass lays the selected statement out as fm_draw
; does and inverts the pieces of the cursor's node on each line inside the window, drawing no text.
; in: as fm_draw. Out, registers, interrupt state and stack: fm_pass in fm/fm.z80. Reads no library. Writes
; fm's variables (fv_limit, fv_x0, fv_row, fv_lo, fv_hi, fv_cc, fv_line, fv_show, fv_cptr, fv_cs, fv_rowb,
; cu_prepare's fv_cf, fv_cl and fv_x1, and cu_end's), the records fo_fresh rewrites, and the canvas's frame
; and ui_dirty as cu_end does.
; The walk has its own line loop and ends on the first of three things: fy_window's carry (the line
; and every later one are below the window), cu_end clearing fv_cc (the node's last piece is done), or
; no token left. A node that fills its last line to the end keeps fv_cc set: the walk takes one more
; line when that line is inside the window and a token is left, else it ends with fv_cc set, which a
; later fm_draw clears. A node that runs to the statement's end ends on the tokens.
; A cursor of FFh inverts nothing. For a node the table has none for cu_prepare leaves fv_cc clear and the pass
; inverts nothing: a guard, since fm_cursor refuses such a node and fm_select clears the cursor.
pass_body:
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
	xor a
	ld (fv_cc),a
	ld (fv_line),a
	ld (fv_show),a
	ld a,(fv_curn)
	inc a
	call nz,cu_prepare
	ld a,(fv_cc)
	or a
	jr z,ps_done
	ld a,(fv_count)
	or a
	jr z,ps_done
	exx
	ld b,a
	ld hl,(fv_tok)
	exx
ps_line:
	ld hl,fv_line
	inc (hl)
	call fy_window
	jr c,ps_done
	ld a,(fv_show)
	or a
	jr z,ps_scan
	exx
	ld (fv_cptr),hl
	ld a,(fv_count)
	sub b
	ld (fv_cs),a
	exx
	call ly_scan
	call cu_end
	ld a,(fv_cc)
	or a
	jr z,ps_done
	jr ps_more
ps_scan:
	call ly_scan
ps_more:
	exx
	ld a,b
	exx
	or a
	jr nz,ps_line
ps_done:
	xor a
	ld b,a
	jp fm_leave

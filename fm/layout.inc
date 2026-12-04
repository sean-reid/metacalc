; ly_draw and the window code under it, which draw a line of tokens inside a window, and ct_slot. The
; code that lays the tokens out in lines sits in the canvas's padding: fm_rows is rows_body in
; fm/ft_deepest.inc, fm_draw is draw_body and ly_scan in fm/draw_body.inc, the line breaker fm_lay is
; fm/fm_lay.inc, fm_count is fm/fm_count.inc and fy_window is fm/fy_window.inc.

; out: HL = the selected statement's byte in fv_rows. Destroys AF DE.
ct_slot:
	ld a,(fv_hdr)
	rrca
	rrca
	rrca
	and $1F
	ld e,a
	ld d,0
	ld hl,fv_rows
	add hl,de
	ret

; ly_scan for a line inside the window, drawing it on text row fv_rowb. The glyph codes of tokens
; one column apart are put together in FM_SCRATCH and drawn with one ui_text, which leaves one
; blank column between glyphs; a token farther from the one before it starts a run at the x after
; the last glyph plus its gap. A run is also cut after FM_RUN_MAX codes and continues one column on.
ly_draw:
	ld a,(fv_x0)
	ld l,a
	ld h,0
	ld (fv_x),hl
	ld de,FM_SCRATCH
	exx
	inc hl
	ld a,(fv_limit)
	sub (hl)
	jr nc,dw_room
	xor a
dw_room:
	ld c,a
	dec hl
	ld a,(hl)
	inc hl
	inc hl
	inc hl
	bit FM_ELLIPSIS,(hl)
	jp nz,dw_first
	inc hl
	dec b
	exx
dw_copy:
	ld hl,-FM_SCRATCH-FM_RUN_MAX
	add hl,de
	jr c,dw_cut
dw_go:
	ld l,a
	ld h,0
	add hl,hl
	ld bc,FM_GLYPHS+3
	add hl,bc
	ld c,(hl)
	inc hl
	ld b,(hl)
	ld hl,FM_GLYPHS+1
	add hl,bc
	ld c,(hl)
	inc hl
	ld b,0
	ldir
	exx
dw_next:
	ld a,b
	or a
	jr z,dw_last
	ld a,(hl)
	ex af,af'
	inc hl
	ld a,(hl)
	inc hl
	ld d,(hl)
	add a,d
	jr c,dw_wrap
	ld e,a
	ld a,c
	sub e
	jr c,dw_wrap
	ld c,a
	inc hl
	bit FM_ELLIPSIS,(hl)
	jr nz,dw_ell
	inc hl
	dec b
	ld a,d
	cp 1
	jr nz,dw_split
	ex af,af'
	exx
	jr dw_copy
dw_split:
	jr c,dw_next
	ld (fv_gap),a
	ex af,af'
	exx
	push af
	call dw_flush
	ld a,(fv_gap)
	ld l,a
	ld h,0
	add hl,de
	ld (fv_x),hl
	ld de,FM_SCRATCH
	pop af
	jr dw_copy
dw_cut:
	push af
	call dw_flush
	inc de
	ld (fv_x),de
	ld de,FM_SCRATCH
	pop af
	jr dw_go
dw_wrap:
	dec hl
	dec hl
dw_last:
	exx

; Draws the run in FM_SCRATCH, ended at DE, at fv_x. out: DE = the x after it.
dw_flush:
	xor a
	ld (de),a
	ld a,(fv_rowb)
	ld b,a
	ld hl,FM_SCRATCH
	ld de,(fv_x)
	jp ui_text

; The ellipsis of a folded node: its code joins the run as a token's codes do, and so do the codes of
; an unknown (fm/unk_draw.inc).
dw_first:
	bit FM_UNKNOWN,(hl)
	jp nz,dw_unk_first
	inc hl
	dec b
	exx
	jr dw_put
dw_ell:
	bit FM_UNKNOWN,(hl)
	jp nz,dw_unk_ell
	inc hl
	dec b
	ld a,d
	cp 1
	exx
	jr z,dw_put
	ld (fv_gap),a
	call dw_flush
	ld a,(fv_gap)
	ld l,a
	ld h,0
	add hl,de
	ld (fv_x),hl
	ld de,FM_SCRATCH
dw_put:
	ld hl,-FM_SCRATCH-FM_RUN_MAX
	add hl,de
	jr nc,dw_room_ell
	call dw_flush
	inc de
	ld (fv_x),de
	ld de,FM_SCRATCH
dw_room_ell:
	ld a,UI_FONT_CH_2026
	ld (de),a
	inc de
	exx
	jp dw_next

; The Try screen's Hyps view (screen_try_draw.inc has the draw's order): under "hyps: N" the hypotheses from the
; frame's first shown, as many as the rows the goal leaves (5 less its rows), each as its number and "." at
; MARGIN and its statement fitted to one row, in the width the model fits it, from x = MARGIN + the indent, which is
; the width of "N." for N hypotheses and 2; the cursor's row inverted. With no hypothesis "none" on row 5.
; Each statement goes through the goal's path, try_term to try_put, one at a time, with the workspace found again for
; each, since fm's session may have mapped the spare page where the workspace lies. An hypothesis the path refuses is
; drawn as the ellipsis. The draw has painted everything else first: the rows reuse APP_BUF and R.
;
; In: TY_FRAME, TY_ROWS, TY_NHYPS. Out: nothing. Destroys every register but IY.

TH_WIDTH	.equ 94
TH_NONE_ROW	.equ 5
TH_ROWS		.equ 5

try_hyps:
	ld a, (TY_NHYPS)
	or a
	jr nz, tyh_some
	ld hl, STY_NO_HYPS
	ld b, TH_NONE_ROW
	jp tyf_ui_text_centered
tyh_some:
	call try_hyps_geometry
tyh_rows:
	ld hl, (TY_FRAME)
	ld de, TYF_TOP
	add hl, de
	ld c, (hl)
	ld a, (TY_NHYPS)
	sub c
	ld b, a
	ld a, TH_ROWS
	ld hl, TY_ROWS
	sub (hl)
	cp b
	jr c, tyh_count
	ld a, b
tyh_count:
	ld b, a
tyh_loop:
	push bc
	ld a, c
	call try_hyp_row
	pop bc
	inc c
	djnz tyh_loop
	ret

; In: TY_NHYPS, not 0. Sets TY_INDENT, TY_FWIDTH and TY_FROWS, and leaves "N." in TY_R. Destroys every register but IY.
try_hyps_geometry:
	ld a, (TY_NHYPS)
	ld l, a
	ld h, 0
	ld de, TY_R
	call tyf_dec
	call tyh_dot
	ld hl, TY_R
	call tyf_ui_text_width
	ld a, l
	add a, 2
	ld (TY_INDENT), a
	ld e, a
	ld a, TH_WIDTH
	sub e
	ld (TY_FWIDTH), a
	ld a, 1
	ld (TY_FROWS), a
	ret

; In: DE = after a number's digits. Writes "." and the 0.
tyh_dot:
	ld a, UI_FONT_CH_2E
	ld (de), a
	inc de
	xor a
	ld (de), a
	ret

; In: A = a hypothesis's index. Draws its row. TY_ROWS is as it was.
try_hyp_row:
	ld c, a
	ld a, (TY_ROWS)
	ld b, a
	push bc
	ld hl, 0
	ld (TY_TLEN), hl
	call ts_find
	jr c, tyr_paint
	ld (TY_BASE), hl
	pop bc
	push bc
	ld a, c
	ld ix, (TY_BASE)
	call eg_hyp
	or a
	jr nz, tyr_paint
	call try_term
	call try_goal
tyr_paint:
	pop bc
	ld a, b
	ld (TY_ROWS), a
	ld hl, (TY_FRAME)
	ld de, TYF_TOP
	add hl, de
	ld a, c
	sub (hl)
	add a, b
	add a, 2
	ld b, a
	push bc
	ld a, c
	inc a
	ld l, a
	ld h, 0
	ld de, TY_R
	call tyf_dec
	call tyh_dot
	pop bc
	push bc
	ld hl, TY_R
	ld de, 1
	call tyf_ui_text
	ld hl, (TY_TLEN)
	ld a, h
	or l
	jr z, tyr_cut
	pop bc
	push bc
	ld l, b
	ld h, 0
	ld a, (TY_FWIDTH)
	ld d, a
	ld a, (TY_INDENT)
	inc a
	ld e, a
	ld c, b
	inc c
	call tyf_fm_draw
	jr tyr_mark
tyr_cut:
	ld a, UI_FONT_CH_2026
	ld (TY_R), a
	xor a
	ld (TY_R + 1), a
	pop bc
	push bc
	ld hl, TY_R
	ld a, (TY_INDENT)
	inc a
	ld e, a
	ld d, 0
	call tyf_ui_text
tyr_mark:
	pop bc
	ld hl, (TY_FRAME)
	ld de, TYF_AT
	add hl, de
	ld a, c
	cp (hl)
	ret nz
	ld a, b
	jp tyf_ui_invert_row

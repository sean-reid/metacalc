; The Try screen's Tree view (screen_try.inc has the kind's header): the model's Proving::draw_tree over the frame's view 2,
; drawn in parts since a row of the tree costs up to 0.8 s.
;
; Frame: byte 6 is 2, byte 14 the row under the cursor and byte 15 the first row shown, 6 rows at most. Byte 10 holds the rows
; of the window that still lack their formula, bit i for the row i places under the first shown; a settled frame's byte 10 is read by
; this view alone (the log's length that bytes 10 and 11 hold is read in a replay's frame). Writers of byte 10: the full draw (ttd,
; 0 and then the rows it drew), the idle call (ty_tree, the bit it takes cleared), the arrows' scrolls (trv_scroll,
; screen_try_tree_move.inc), tyk_clear (0), tyu_land (0, so every landing), the start of Undo's replay (screen_try_step.inc, 0),
; ty_finish (0, for a key's frame, screen_try_finish.inc) and te_saved (the low byte of the log's length). Byte 11 is 1 while the key row shows Go, else 0. Writers of byte 11: the full
; draw (ttd), the arrows (tyk_tree_arrow, trv_keys), tyu_land, the start of Undo's replay and ty_finish for a key's frame (0), and te_saved (the high byte).
; A fresh frame holds 0 in both, te_started writing neither; CLEAR leaves byte 11 alone.
;
; The full draw is the key's frame: the title with the busy mark in place of "N open", every shown row's mark at x = 1 + 3 *
; min(depth, 8), the cursor's row inverted, the keys, the formulas blank, and byte 10 set to the rows it drew. Its only engine
; calls are eg_counts and eg_row, one for each row, which gives the row's depth and standing. It does not need a goal on screen
; and leaves frame byte 9 alone, which the full draw of the Candidates and Hyps views writes before anything reads it.
; An idle call with a bit set in byte 10 (try_idle, ty_tree) takes the lowest, clears it and stores the patch TYP_TREE + the
; row for the draw, which clears that row and draws it again with its formula as try_hyp_row draws a hypothesis, the cursor's
; row inverted again; the patch of the last bit adds TYP_TREE_TITLE, which draws the title again as the scan's patch does: the
; busy mark gone unless the scan's mark is up. With no bit set the idle call is the scan's slice (ty_scan). The formula is at
; x + 7 in the width 87 - 3 * min(depth, 8), fitted to one row, or the ellipsis when the goal's term is past TY_TERM_ROOM or
; the path refuses it.
;
; The keys (screen_try_key.inc): F5 and CLEAR go back to the Candidates view, F2 and F3 do nothing, the arrows move the cursor
; (screen_try_tree_move.inc), Enter and F1 are Go (tyk_go), F4 is Undo. Go on an open row lands on its goal (tyu_land,
; no step, nothing appended to the log); on any other row it stays.
;
; In: HL = the frame. Out: nothing. Destroys every register but IY. Interrupts and ports as the caller had them. Stack, the
; stub's return address counted, interrupts off: F5 26 bytes on the stub OS and 40 on the reference OS, the full draw 30 and 44, a
; row's patch 30 and 44, Go 26 and 40, Undo in the view 26 and 40; the idle call 8 on both: the caller's return address, the far call's 4
; bytes and the 2 that try_idle pushes for the frame, ty_tree pushing nothing. An interrupt taken adds the handler's
; frame, the stub OS handler's 4 bytes,
; up to 16 on the reference OS as forced in screen_dist.inc; neither is measured in this screen.

TYP_TREE	.equ $10
TYP_TREE_TITLE	.equ $20
TRV_ROWS		.equ 6
TRV_MARK		.equ 7
TRV_I		.equ TY_NHYPS
TRV_GO		.equ TY_UNBOUND

try_tree_draw:
	ld l, (ix + 2)
	ld h, (ix + 3)
	ld (TY_NUM), hl
	ld hl, 0
	ld (APP_STAGE_TAG), hl
	ld (TY_NOPEN), hl
	xor a
	ld (TRV_GO), a
	ld (TY_GOAL), a
	ld (ix + TYF_BITS), a
	call tyf_ui_clear
	call ts_find
	jr c, ttd_stage
	ld (TY_BASE), hl
	call tyf_eg_counts
	ld a, d
	ld (TY_NOPEN), a
	ld b, 0
ttd_row:
	push bc
	ld a, b
	ld c, 0
	call trv_row
	pop bc
	jr c, ttd_drawn
	inc b
	ld a, b
	cp TRV_ROWS
	jr c, ttd_row
ttd_drawn:
	ld c, b
	xor a
	inc c
	jr ttd_next
ttd_bit:
	scf
	rla
ttd_next:
	dec c
	jr nz, ttd_bit
	ld ix, (TY_FRAME)
	ld (ix + TYF_BITS), a
ttd_stage:
	call try_stage
	ld hl, try_block_tree
	ld de, TY_TEXT + TB_BASE
	ld bc, TB_SIZE - TB_BASE
	ldir
	ld ix, (TY_FRAME)
	ld a, (TRV_GO)
	ld (ix + TYF_SHOWN), a
	ld hl, STY_KEYS_GO
	or a
	jr nz, ttd_keys
	ld hl, STY_KEYS_NONE
ttd_keys:
	call tyf_ui_soft_keys
	ld ix, (TY_FRAME)
	ld a, (ix + TYF_BITS)
	ld (TY_UNBOUND), a
	call try_mark_text
	jp try_title

; In: A = the window row 0 to 5, C = 1 to draw the formula too, TY_FRAME. Finds the workspace, then draws the row: cleared, its
; mark, the formula when asked, inverted when it is the cursor's. Out: carry set and nothing drawn when the tree has no such row
; or the workspace is not found; TRV_GO is 1 when the row is the cursor's and open, 0 when it is the cursor's and not.
; Destroys every register but IY.
trv_row:
	ld (TRV_I), a
	ld ix, (TY_FRAME)
	add a, (ix + TYF_TTOP)
	ld (TY_INDENT), a
	ld a, c
	ld (TY_FROWS), a
	call ts_find
	ret c
	ld (TY_BASE), hl
	ld a, (TY_INDENT)
	call tyf_eg_row
	or a
	jr z, ttr_found
	scf
	ret
ttr_found:
	push hl
	ld ix, (TY_FRAME)
	ld a, (TRV_I)
	add a, (ix + TYF_TTOP)
	cp (ix + TYF_TAT)
	jr nz, ttr_geometry
	ld a, c
	or a
	ld a, 0
	jr nz, ttr_open
	inc a
ttr_open:
	ld (TRV_GO), a
ttr_geometry:
	ld a, d
	cp 9
	jr c, ttr_depth
	ld a, 8
ttr_depth:
	ld e, a
	add a, a
	add a, e
	inc a
	ld (TY_INDENT), a
	ld e, a
	ld a, 88
	sub e
	ld (TY_FWIDTH), a
	ld a, c
	ld b, UI_FONT_CH_3F
	or a
	jr z, ttr_glyph
	ld b, UI_FONT_CH_2713
	cp 2
	jr z, ttr_glyph
	ld b, 0
ttr_glyph:
	ld a, b
	ld (TY_R), a
	xor a
	ld (TY_R + 1), a
	ld a, (TRV_I)
	inc a
	ld b, 1
	call tyf_ui_clear_rows
	ld a, (TRV_I)
	inc a
	ld b, a
	ld a, (TY_INDENT)
	ld e, a
	ld d, 0
	ld hl, TY_R
	call tyf_ui_text
	pop hl
	ld a, (TY_FROWS)
	or a
	jr z, ttr_cursor
	ld de, 0
	ld (TY_TLEN), de
	ld a, 1
	ld (TY_FROWS), a
	call try_term
	call try_goal
	ld a, (TRV_I)
	inc a
	ld b, a
	ld a, (TY_INDENT)
	add a, TRV_MARK
	ld e, a
	ld hl, (TY_TLEN)
	ld a, h
	or l
	jr z, ttr_cut
	ld l, b
	ld h, 0
	ld a, (TY_FWIDTH)
	ld d, a
	ld c, b
	inc c
	call tyf_fm_draw
	jr ttr_cursor
ttr_cut:
	ld a, UI_FONT_CH_2026
	ld (TY_R), a
	xor a
	ld (TY_R + 1), a
	ld d, a
	ld hl, TY_R
	call tyf_ui_text
ttr_cursor:
	ld ix, (TY_FRAME)
	ld a, (TRV_I)
	add a, (ix + TYF_TTOP)
	cp (ix + TYF_TAT)
	jr nz, ttr_done
	ld a, (TRV_I)
	inc a
	call tyf_ui_invert_row
ttr_done:
	or a
	ret

; In: A = scr_patch, TYP_TREE or TYP_TREE_TITLE + TYP_TREE + the row. Draws that row with its formula and, for the last, the title.
try_tree_patch:
	cp TYP_TMOVE
	jp nc, trv_arrow
	push af
	ld ix, (TY_FRAME)
	ld l, (ix + 2)
	ld h, (ix + 3)
	ld (TY_NUM), hl
	ld hl, 0
	ld (APP_STAGE_TAG), hl
	and 7
	ld c, 1
	call trv_row
	pop af
	bit 5, a
	ret z
	xor a
	jp trv_title

; In: IX = the frame, view 2. The idle call: the next row's patch, or the scan's slice when every formula is drawn.
ty_tree:
	ld a, (ix + TYF_BITS)
	or a
	jp z, ty_scan
	ld b, 0
	ld c, a
tyt_find:
	srl c
	jr c, tyt_got
	inc b
	jr tyt_find
tyt_got:
	ld c, a
	dec a
	and c
	ld (ix + TYF_BITS), a
	ld a, TYP_TREE
	jr nz, tyt_row
	or TYP_TREE_TITLE
tyt_row:
	or b
	ld (scr_patch), a
	ld a, SCR_REDRAW
	scf
	ret

; In: TY_FRAME, the key Enter or F1 in the view. Out: as tyk_aply. Go to the cursor's row when it is open: its goal is the goal
; on screen through tyu_land. No other row changes anything.
tyk_go:
	call ts_find
	jp c, tyu_stay
	ld (TY_BASE), hl
	ld (TY_LOG), de
	ld ix, (TY_FRAME)
	ld a, (ix + TYF_TAT)
	call tyf_eg_row
	or a
	jp nz, tyu_stay
	ld a, c
	or a
	jp nz, tyu_stay
	ld a, e
	ld (TY_GOAL), a
	jp tyu_land

; In: TY_BASE, TY_FRAME, TY_GOAL. Puts the cursor on the row of the goal and the first shown as the model's Cursor::to(row, 6)
; gives it: the row of the goal, 0 for none. Out: IX = the frame. Destroys every register but IX and IY.
trv_cursor:
	ld a, (TY_GOAL)
	call tyf_eg_row_of
	or a
	jr z, ttc_row
	ld b, 0
ttc_row:
	ld ix, (TY_FRAME)
	ld (ix + TYF_TAT), b
	ld a, b
	sub TRV_ROWS - 1
	jr nc, ttc_top
	xor a
ttc_top:
	ld (ix + TYF_TTOP), a
	ret

; In: the key F5, B = the view, TY_FRAME. Opens the view, or goes back to Candidates from it.
tyk_tree:
	ld a, b
	cp TYF_TREE
	jp z, tyk_clear
	call ts_find
	jp c, tyk_stay
	ld (TY_BASE), hl
	ld ix, (TY_FRAME)
	ld a, (ix + TYF_GOAL)
	ld (TY_GOAL), a
	call trv_cursor
	ld (ix + TYF_VIEW), TYF_TREE
	jp tyk_redraw

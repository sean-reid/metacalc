; The Try screen's candidate list as it is drawn (screen_try_scan.inc has the scan that fills it and the block's layout):
; the rows of the Candidates view, the mark's text and the scan's partial draws.

; The list in the Candidates view, from the row after "hyps: N": the rows from the frame's first shown, as many as the
; rows the goal leaves (5 less its rows in TY_ROWS), each the label cut to the room its right text leaves and at the
; right "+k" with the mark's glyph and a space before it for an assertion the status table marks unchecked or failed,
; the cursor's row inverted; "not known yet" for a bare unknown and "no candidates" once the scan ended with none,
; centred; nothing while the scan runs with no hit or never ran. Every row finds the workspace again, since the reader and the
; status table may move it. In: TY_FRAME, TY_ROWS. Out: nothing. Destroys every register but IY.
try_cands:
	ld hl, 0
	ld (APP_STAGE_TAG), hl
	call ts_find
	ret c
	ld de, EG_SIZE
	add hl, de
	ld (TC_CB), hl
	push hl
	pop ix
	ld hl, tc_unknown
	ld a, (ix + CB_UNK)
	or a
	jr nz, tcd_text
	ld a, (ix + CB_COUNT)
	or a
	jr nz, tcd_rows
	ld a, (ix + CB_DONE)
	dec a
	ret nz
	ld hl, tc_none
tcd_text:
	ld de, TY_CUT
	call try_copy
	ld a, (TY_ROWS)
	ld c, a
	ld a, 5
	sub c
	srl a
	add a, c
	add a, 2
	ld b, a
	ld hl, TY_CUT
	jp tyf_ui_text_centered
tcd_rows:
	ld (TC_COUNT), a
	ld ix, (TY_FRAME)
	ld a, (ix + TYF_FIRST)
	ld (TC_AT), a
	ld a, (TY_ROWS)
	ld c, a
	add a, 2
	ld (TC_ROW), a
	ld a, 5
	sub c
	ld (TC_LEFT), a
tcd_loop:
	ld a, (TC_LEFT)
	or a
	ret z
	ld a, (TC_COUNT)
	ld hl, TC_AT
	cp (hl)
	ret z
	ret c
	call tcd_row
	ld hl, TC_AT
	inc (hl)
	ld hl, TC_ROW
	inc (hl)
	ld hl, TC_LEFT
	dec (hl)
	jr tcd_loop

; In: TC_AT the entry, TC_ROW its screen row. Draws the row.
tcd_row:
	call ts_find
	ret c
	ld de, EG_SIZE + CB_LIST
	add hl, de
	ld b, h
	ld c, l
	ld a, (TC_AT)
	ld e, a
	ld d, 0
	ld h, d
	ld l, e
	add hl, hl
	add hl, de
	add hl, bc
	ld e, (hl)
	inc hl
	ld d, (hl)
	inc hl
	ld a, (hl)
	ld (TC_K), a
	ld (TC_N), de
	ex de, hl
	ld de, TY_LABEL
	call tyf_label
	or a
	jr z, tcr_label
	xor a
	ld (TY_LABEL), a
tcr_label:
	ld hl, (TC_N)
	call tyf_store_get
	ld de, TY_RIGHT
	or a
	jr nz, tcr_plain
	ld a, b
	or a
	ld c, UI_FONT_CH_3F
	jr z, tcr_glyph
	cp 2
	jr nz, tcr_plain
	ld c, UI_FONT_CH_2717
tcr_glyph:
	ld a, c
	ld (de), a
	inc de
	ld a, UI_FONT_CH_20
	ld (de), a
	inc de
tcr_plain:
	ld a, UI_FONT_CH_2B
	ld (de), a
	inc de
	ld a, (TC_K)
	ld l, a
	ld h, 0
	call tyf_dec
	xor a
	ld (de), a
	ld hl, TY_RIGHT
	call tyf_room
	ld hl, TY_LABEL
	ld de, TY_CUT
	ld b, LIST_LABEL_MAX + 2
	call tyf_ui_truncate
	ld ix, (TY_FRAME)
	ld a, (ix + TYF_CUR)
	ld hl, TC_AT
	cp (hl)
	ld c, 0
	jr nz, tcr_draw
	inc c
tcr_draw:
	ld a, (TC_ROW)
	ld b, a
	ld hl, TY_CUT
	ld de, TY_RIGHT
	jp tyf_ui_list_row

; In: TY_BASE. Sets TY_UNBOUND to 1 when the scan's mark is up, which the draw of a goal reads, else 0.
try_scan_up:
	ld hl, (TY_BASE)
	ld de, EG_SIZE + CB_MARK
	add hl, de
	ld a, (hl)
	ld (TY_UNBOUND), a
	ret

; Puts the mark in TY_RIGHT over "N open" when TY_UNBOUND says it is up and a goal is on screen.
try_mark_text:
	ld a, (TY_GOAL)
	inc a
	ret z
	ld a, (TY_UNBOUND)
	or a
	ret z
	ld hl, TY_RIGHT
	ld (hl), UI_FONT_CH_2026
	inc hl
	ld (hl), 0
	ret

; The partial draws of the scan (screen_try_part.inc sends them here): A = TYP_TITLE to TYP_TITLE_ROW, TY_FRAME, TY_ROWS.
; The title's row is cleared and drawn again with the mark as the scan says, then the newest entry's row is drawn as try_cands
; draws it, or the list's rows are cleared and drawn again for an empty list.
try_scan_patch:
	sub TYP_TITLE - 1
	ld (TC_FLAGS), a
	rrca
	call c, try_title_patch
	ld a, (TC_FLAGS)
	and 4
	jr nz, tcd_new
	ld a, (TC_FLAGS)
	and 2
	ret z
	call tpp_area
	call tyf_ui_clear_rows
	jp try_cands

; The newest entry's row, which lies in the window. In: TY_FRAME, TY_ROWS. Destroys every register but IY.
tcd_new:
	call ts_find
	ret c
	ld de, EG_SIZE + CB_COUNT
	add hl, de
	ld a, (hl)
	ld (TC_COUNT), a
	dec a
	ld c, a
	ld b, 1
	jr tcd_go

; In: B = the rows to draw, C = the first entry, TY_FRAME, TY_ROWS. Draws the entries from C in their rows as try_cands does,
; up to the last one found. Destroys every register but IY.
tcd_part:
	push bc
	call ts_find
	pop bc
	ret c
	ld de, EG_SIZE + CB_COUNT
	add hl, de
	ld a, (hl)
	ld (TC_COUNT), a
tcd_go:
	ld a, c
	ld (TC_AT), a
	ld hl, (TY_FRAME)
	ld de, TYF_FIRST
	add hl, de
	sub (hl)
	ld hl, TY_ROWS
	add a, (hl)
	add a, 2
	ld (TC_ROW), a
	ld a, b
	ld (TC_LEFT), a
	jp tcd_loop

try_title_patch:
	ld ix, (TY_FRAME)
	ld l, (ix + 2)
	ld h, (ix + 3)
	ld (TY_NUM), hl
	ld a, (ix + TYF_GOAL)
	ld (TY_GOAL), a
	ld hl, 0
	ld (APP_STAGE_TAG), hl
	ld (TY_NOPEN), hl
	call ts_find
	ret c
	ld (TY_BASE), hl
	call tyf_eg_counts
	ld a, d
	ld (TY_NOPEN), a
	call try_scan_up
try_title_row:
	xor a
	ld b, 1
	call tyf_ui_clear_rows
	call try_stage
	call try_mark_text
	jp try_title

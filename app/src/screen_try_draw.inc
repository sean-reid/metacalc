; The Try screen's draw (screen_try.inc has the kind's header). The title is the theorem's label cut to the room
; "N open" leaves and that text; the goal in up to two rows from row 1 as the model's fitted(goal, STATEMENT_WIDTH, 2)
; at x = THM_GUTTER, or one row of the ellipsis when the term does not fit TY_TERM_ROOM, the builder (try_build.inc) refuses
; it or fm does; "hyps: N" on the row under it, and under that the Hyps view's rows (screen_try_hyps.inc) when
; the frame's view is 1, else nothing, and the keys. Every draw writes the goal's rows to the frame's byte 9, since the
; hypothesis cursor's page is 5 less them. With no goal open: "Proof
; finished" and the conclusion in up to four rows from row 2 when no unknown is unbound and the finish's verdict V_FIN is
; clean (try_facts folds both into TY_UNBOUND, and a status of eg_unbound that is not 0 counts as an unknown left), else
; "No open goals" and "Not valid yet", with the keys blank, blank, blank, Undo, Tree.
;
; The order of a draw. Every engine call comes first (try_facts): the counts, the hypotheses, and the goal's term written
; to TY_TERM and the unbound count, since the engine writes the 194 bytes of EG_FIXED, which are fm's tokens' place. The
; term lies in EG_ITEM, so try_term empties fm's store before it resolves the term: opening fm reads the library through
; FM_SCRATCH. Then the tokens of the term in TY_TOK and the unknowns' ids in R from the builder on the data page, the tree
; and the ids to fm's tree store, the tokens copied to FM_SCRATCH over the term, fm_put, fm_fit and fm_clip, with no
; engine or reader call between the copy and fm_put. Then the strings are staged and the canvas drawn. Nothing reads the
; workspace between fm's first call and its last: the workspace may lie above C000h, where fm's session has the spare page
; mapped, so the screen holds its base only from ts_find to try_facts's last engine call. ts_find answering that no
; session is open draws "No open goals" and "Not valid yet" and no goal.
;
; The title shows an ellipsis for "N open" while the scan's mark is up (the block's CB_MARK; try_scan_up reads it into
; TY_UNBOUND once the workspace is found, and try_mark_text puts it in TY_RIGHT), and the Candidates view draws its list
; with try_cands after the goal and "hyps: N", which finds the workspace again for each row.
;
; With scr_patch not 0 the draw is screen_try_part.inc's and writes only the rows the key or the idle slice changed. A frame in the
; Tree view (view 2, tested as bit 1 of the view byte) is drawn by screen_try_tree.inc's try_tree_draw, which neither needs a
; goal nor writes the frame's byte 9.
; In: HL = the frame. Out: nothing. Destroys every register but IY. Interrupts and ports as the caller had them. Stack,
; the stub's return address counted, interrupts off: 30 bytes on the stub OS and 42 on the reference OS in the Candidates
; view with no row in its list, 34 and 48 with a row, and 32 and 46 in the Hyps view; the stub OS's 30 is the canvas's text
; and the rest are the OS's lookup, under try_cands' ts_find, tcd_row's ty_status and try_hyp_row's ts_find; an interrupt taken adds
; the handler's frame, the stub OS handler's 4 bytes,
; up to 16 on the reference OS as forced in screen_dist.inc; neither is measured in this screen.

TY_WIDTH	.equ 92
TY_RIGHT	.equ TY_R
TY_HYPS		.equ TY_RIGHT + 12
TY_LABEL	.equ TY_HYPS + 12
TY_CUT		.equ TY_LABEL + LIST_LABEL_MAX + 1
TY_TEXT_END	.equ TY_CUT + LIST_LABEL_MAX + 2
#if TY_TEXT_END > TY_R_END
 .error "the Try screen's title and counts do not fit R"
#endif

TN_TITLE	.equ TY_R
TN_TITLE_SIZE	.equ 8
TN_L1		.equ TN_TITLE + TN_TITLE_SIZE
TN_STRIDE	.equ 24
TN_L2		.equ TN_L1 + TN_STRIDE
TN_L3		.equ TN_L2 + TN_STRIDE
#if (TN_L3 + TN_STRIDE) > TY_R_END
 .error "the Try screen's notice does not fit R"
#endif

try_draw:
	ld (TY_FRAME), hl
	push hl
	pop ix
	ld a, (ix + TYF_OPEN)
	cp TYF_REPLAY
	jr c, td_settled
	cp TYF_NOTICE
	jp z, try_draw_notice
	jp try_draw_pending
td_settled:
	ld a, (scr_patch)
	or a
	jp nz, try_part
	bit 1, (ix + TYF_VIEW)
	jp nz, try_tree_draw
	inc hl
	inc hl
	ld e, (hl)
	inc hl
	ld d, (hl)
	ld (TY_NUM), de
	inc hl
	inc hl
	ld a, (hl)
	ld (TY_GOAL), a
	ld hl, 0
	ld (APP_STAGE_TAG), hl
	ld (TY_TLEN), hl
	ld (TY_NOPEN), hl
	ld a, 1
	ld (TY_ROWS), a
	ld (TY_UNBOUND), a
	inc a
	ld (TY_FROWS), a
	ld a, TY_WIDTH
	ld (TY_FWIDTH), a
	call ts_find
	jr c, td_lost
	ld (TY_BASE), hl
	call try_facts
	ld a, (TY_GOAL)
	cp $FF
	jr nz, td_goal
	ld a, (TY_UNBOUND)
	or a
	call z, try_statement
	jr td_paint
td_lost:
	ld a, $FF
	ld (TY_GOAL), a
	jr td_paint
td_goal:
	call try_scan_up
	call try_goal
td_paint:
	ld a, (TY_ROWS)
	ld hl, (TY_FRAME)
	ld de, TYF_ROWS
	add hl, de
	ld (hl), a
	call tyf_ui_clear
	call try_stage
	call try_mark_text
	call try_title
	ld a, (TY_GOAL)
	cp $FF
	jr z, td_none
	ld hl, (TY_TLEN)
	ld a, h
	or l
	jr z, td_ellipsis
	ld hl, 1
	ld de, (TY_WIDTH << 8) | THM_GUTTER
	ld bc, (1 << 8) | (THM_ROWS + 1)
	call tyf_fm_draw
	jr td_hyps
td_ellipsis:
	ld hl, STY_ELLIPSIS
	ld de, THM_GUTTER
	ld b, 1
	call tyf_ui_text
td_hyps:
	ld a, (TY_ROWS)
	inc a
	ld b, a
	ld hl, TY_HYPS
	ld de, 1
	call tyf_ui_text
	ld hl, (TY_FRAME)
	ld de, TYF_VIEW
	add hl, de
	ld a, (hl)
	or a
	jr nz, td_view
	call try_cands
	ld hl, STY_KEYS
	jp tyf_ui_soft_keys
td_view:
	ld hl, STY_KEYS_HYPS
	call tyf_ui_soft_keys
	jp try_hyps
td_none:
	ld a, (TY_UNBOUND)
	or a
	jr nz, td_open
	ld hl, STY_FINISHED
	ld b, 1
	call tyf_ui_text_centered
	ld hl, 2
	ld de, (TY_WIDTH << 8) | THM_GUTTER
	ld bc, (1 << 8) | (THM_ROWS + 1)
	call tyf_fm_draw
	jr td_blank
td_open:
	ld hl, STY_NONE
	ld b, 1
	call tyf_ui_text_centered
	ld hl, STY_INVALID
	ld b, 2
	call tyf_ui_text_centered
td_blank:
	ld hl, STY_KEYS_NONE
	jp tyf_ui_soft_keys

; The title: the label of TY_LABEL cut to the room TY_RIGHT leaves, then TY_RIGHT. Destroys every register but IY.
try_title:
	ld hl, TY_RIGHT
	call tyf_room
	ld hl, TY_LABEL
	ld de, TY_CUT
	ld b, LIST_LABEL_MAX + 2
	call tyf_ui_truncate
	ld hl, TY_CUT
	ld de, TY_RIGHT
	jp tyf_ui_title

; The frame of a replay or a finish under way: the label, an ellipsis after it when the frame is TYF_MARK or TYF_FINISH, an
; empty body and blank keys. It calls no engine entry. In: IX = the frame.
try_draw_pending:
	ld e, (ix + TYF_OPEN)
	ld l, (ix + 2)
	ld h, (ix + 3)
	ld (TY_NUM), hl
	ld hl, 0
	ld (APP_STAGE_TAG), hl
	ld (TY_NOPEN), hl
	ld a, e
	push af
	call tp_clear
	call try_stage
	pop af
	ld hl, TY_RIGHT
	ld (hl), 0
	cp TYF_MARK
	jr z, tp_mark
	cp TYF_FINISH
	jr nz, tp_title
tp_mark:
	ld (hl), UI_FONT_CH_2026
	inc hl
	ld (hl), 0
tp_title:
	call try_title
	ld a, (scr_patch)
	or a
	ret nz
	ld hl, STY_KEYS_WAIT
	jp tyf_ui_soft_keys

; Clears the canvas, or only the title's row for the partial draw of the replay's mark.
tp_clear:
	ld a, (scr_patch)
	or a
	jp z, tyf_ui_clear
	xor a
	ld b, 1
	jp tyf_ui_clear_rows

; The notice this screen draws itself, the frame's byte 5 its text's number: the title, up to three lines centred from
; row 2 for three and row 3 for fewer, and Back. In: IX = the frame.
try_draw_notice:
	ld hl, 0
	ld (APP_STAGE_TAG), hl
	ld a, (ix + TYF_GOAL)
	push af
	call tyf_ui_clear
	ld hl, try_block
	ld de, TY_TEXT
	ld bc, TB_BASE
	ldir
	pop af
	ld c, a
	add a, a
	ld e, a
	ld d, 0
	ld hl, try_titles
	add hl, de
	ld e, (hl)
	inc hl
	ld d, (hl)
	ex de, hl
	ld de, TN_TITLE
	call try_copy
	ld a, c
	ld e, a
	add a, a
	add a, e
	add a, a
	ld e, a
	ld d, 0
	ld hl, try_lines
	add hl, de
	ld b, 3
	ld de, TN_L1
tn_copy:
	push bc
	push de
	ld c, (hl)
	inc hl
	ld b, (hl)
	inc hl
	push hl
	ld h, b
	ld l, c
	call try_copy
	pop hl
	pop de
	ld bc, TN_STRIDE
	ex de, hl
	add hl, bc
	ex de, hl
	pop bc
	djnz tn_copy
	ld a, (TN_L3)
	or a
	ld a, 3
	jr z, tn_rows
	dec a
tn_rows:
	ld (TY_ROWS), a
	ld hl, TN_L1
	call tn_line
	ld hl, TN_L2
	call tn_line
	ld hl, TN_L3
	call tn_line
	ld hl, TN_TITLE
	ld de, STY_BLANK
	call tyf_ui_title
	ld hl, STY_KEYS_BACK
	jp tyf_ui_soft_keys

; In: HL = a line, TY_ROWS = its row. Draws it when it is not empty and moves TY_ROWS on.
tn_line:
	ld a, (hl)
	or a
	ret z
	ld a, (TY_ROWS)
	ld b, a
	inc a
	ld (TY_ROWS), a
	jp tyf_ui_text_centered

; Copies the constant strings to TY_TEXT and builds TY_RIGHT ("N open"), TY_HYPS ("hyps: N") and the label of the
; theorem in TY_LABEL, which is empty when the reader refuses it. Destroys every register but IY.
try_stage:
	ld hl, try_block
	ld de, TY_TEXT
	ld bc, TB_BASE
	ldir
	ld a, (TY_NOPEN)
	ld l, a
	ld h, 0
	ld de, TY_RIGHT
	call tyf_dec
	ld hl, STY_OPEN
	call try_copy
	ld hl, STY_HYPS
	ld de, TY_HYPS
	call try_copy
	dec de
	ld a, (TY_NHYPS)
	ld l, a
	ld h, 0
	call tyf_dec
	xor a
	ld (de), a
	ld hl, (TY_NUM)
	ld de, TY_LABEL
	call tyf_label
	or a
	ret z
	xor a
	ld (TY_LABEL), a
	ret

; The conclusion of the theorem fitted to four rows, for the finished proof. Out: nothing; a refusal leaves
; whatever fm holds, which the draw then shows.
try_statement:
	ld hl, (TY_NUM)
	ld e, $FF
	call tyf_fm_statement
	cp THM_FM_NOT_OPEN
	jr nz, ts_loaded
	call tyf_fm_open
	or a
	ret nz
	ld hl, (TY_NUM)
	ld e, $FF
	call tyf_fm_statement
ts_loaded:
	or a
	ret nz
	ld b, 4
	ld d, TY_WIDTH
	ld e, TY_WIDTH
	call tyf_fm_fit
	or a
	ret nz
	ld b, 4
	ld d, TY_WIDTH
	jp tyf_fm_clip

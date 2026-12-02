; The Try screen's draw (screen_try.inc has the kind's header). The title is the theorem's label cut to the room
; "N open" leaves and that text; the goal in up to two rows from row 1 as the model's fitted(goal, STATEMENT_WIDTH, 2)
; at x = THM_GUTTER, or one row of the ellipsis when the goal holds an unknown, does not fit TY_TERM_ROOM or TY_TOK_ROOM,
; or fm refuses it; "hyps: N" on the row under it, and under that the Hyps view's rows (screen_try_hyps.inc) when
; the frame's view is 1, else nothing, and the keys. Every draw writes the goal's rows to the frame's byte 9, since the
; hypothesis cursor's page is 5 less them. With no goal open: "Proof
; finished" and the conclusion in up to four rows from row 2 when no unknown is unbound, else "No open goals" and "Not
; valid yet", with the keys blank, blank, blank, Undo, Tree.
;
; The order of a draw. Every engine call comes first (try_facts): the counts, the hypotheses, the goal's term written
; to TY_TERM and the unbound count, since the engine writes the 194 bytes of EG_FIXED, which are fm's tokens' place.
; Then the tokens of the term in TY_TOK, the store of fm emptied, the tokens copied to FM_SCRATCH, the tree to fm's tree
; store, fm_put, fm_fit and fm_clip, with no engine or reader call between the copy and fm_put. Then the strings are
; staged and the canvas drawn. Nothing reads the workspace between fm's first call and its last: the workspace may
; lie above C000h, where fm's session has the spare page mapped, so the screen holds its base only from ts_find
; to try_facts's last engine call. ts_find answering that no session is open draws "No open goals" and "Not valid
; yet" and no goal.
;
; In: HL = the frame. Out: nothing. Destroys every register but IY.

TY_WIDTH	.equ 92
TY_RIGHT	.equ TY_R
TY_HYPS		.equ TY_RIGHT + 12
TY_LABEL	.equ TY_HYPS + 12
TY_CUT		.equ TY_LABEL + LIST_LABEL_MAX + 1
TY_TEXT_END	.equ TY_CUT + LIST_LABEL_MAX + 2
#if TY_TEXT_END > TY_R_END
 .error "the Try screen's title and counts do not fit R"
#endif

try_draw:
	ld (TY_FRAME), hl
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
	call try_goal
td_paint:
	ld a, (TY_ROWS)
	ld hl, (TY_FRAME)
	ld de, TYF_ROWS
	add hl, de
	ld (hl), a
	call tyf_ui_clear
	call try_stage
	ld hl, TY_RIGHT
	call tyf_room
	ld hl, TY_LABEL
	ld de, TY_CUT
	ld b, LIST_LABEL_MAX + 2
	call tyf_ui_truncate
	ld hl, TY_CUT
	ld de, TY_RIGHT
	call tyf_ui_title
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

; Copies the constant strings to TY_TEXT and builds TY_RIGHT ("N open"), TY_HYPS ("hyps: N") and the label of the
; theorem in TY_LABEL, which is empty when the reader refuses it. Destroys every register but IY.
try_stage:
	ld hl, try_block
	ld de, TY_TEXT
	ld bc, TB_SIZE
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

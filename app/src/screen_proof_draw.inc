; The proof screen's draw (screen_proof.inc has the kind's header): the title, the goal, the by row and the
; subgoals inside the window, the highlight or the marker, and the keys; a draw while a phase is left is the title
; with the theorem's label and mark, an empty body and the keys, with a space and the ellipsis after the mark once the busy
; mark is shown. With scr_patch not 0 the draw is a partial one (screen_proof_part.inc). Strings built here are
; in FM_SCRATCH and PVW_RIGHT, the key labels are staged from proof_block. Every routine here may destroy AF BC DE HL
; and IX.
; proof_draw: In: HL = the frame, interrupts on. Out: interrupts on and the speed as at entry. Stack 28 bytes from
; the return address down, a pending draw and a full settled one alike; a partial draw (screen_proof_part.inc) uses 10
; bytes for a move to a subgoal or to the goal, 12 for the move from the goal to a subgoal with the marker cleared, 16
; when a scroll draws a row and 26 for the busy mark. Writes, apart from the canvas (UI_VARS, UI_FRAME,
; OP1) and the far calls' own memory (FAR_VARS, LIB_STATE, FM_SCRATCH, APP_CRC): APP_STAGE (the staged key labels,
; written by the first draw after another screen's), PVW_FRAME, PVW_OLD (a copy of the frame's selected subgoal, on-goal
; bit and first row, which the rows are placed by), PVW_RIGHT, PVW_TABLE, and in a settled draw PVW_ROWA and PVW_TEMP.
; The frame is not written. The view's rows are drawn when PVW_PHASE is 0 or the view is being refitted by F1, whose rows stay as they were. A display row is drawn when proof_row finds it within the window of PVW_WINDOW rows from
; PVW_OLD's first row, so a view longer than the window shows the rows from the scroll on.

#ifdef LIBRARY
; In: HL = the frame.
proof_draw:
	ld (PVW_FRAME), hl
	push hl
	pop ix
	ld a, (ix + 7)
	ld (PVW_OLD), a
	ld a, (ix + 8)
	and 1
	ld (PVW_OLD + 1), a
	ld l, (ix + 9)
	ld h, (ix + 10)
	ld (PVW_OLD + 2), hl
	ld a, (scr_patch)
	or a
	jp nz, proof_patched
	ld a, (PVW_PHASE)
	or a
	jr z, pdr_whole
	ld a, (PVW_FLAGS)
	and 4
	ret z
pdr_whole:
	call far_ui_clear
	ld hl, proof_block
	ld bc, PROOF_BLOCK_SIZE
	call app_stage_block
	call proof_table
	ld ix, (PVW_FRAME)
	ld l, (ix + 2)
	ld h, (ix + 3)
	call proof_mark
	ld (PVW_RIGHT), a
	call proof_body
	jp nz, pdr_pending
	ld hl, PVW_FLAGS
	bit 1, (hl)
	jr z, pdr_count
	call proof_busy_text
	jr pdr_titled
pdr_count:
	ld a, UI_FONT_CH_20
	ld (PVW_RIGHT + 1), a
	ld ix, (PVW_FRAME)
	call proof_place
	ld de, PVW_RIGHT + 2
	call proof_dec24
	ld a, UI_FONT_CH_2F
	ld (de), a
	inc de
	ld a, (PVW_TOTAL + 2)
	ld hl, (PVW_TOTAL)
	call proof_dec24
	xor a
	ld (de), a
pdr_titled:
	ld hl, PVW_RIGHT
	call proof_title
	ld a, (PVW_INSTORE)
	or a
	jr z, pdr_goal_ellipsis
	ld e, 0FFh
	call far_fm_select
	ld de, (PVW_OLD + 2)
	ld hl, 1
	or a
	sbc hl, de
	ld d, PVW_WIDTH
	ld e, PVW_GUTTER
	ld bc, (1 << 8) | (PVW_WINDOW + 1)
	call far_fm_draw
	jr pdr_marker
pdr_goal_ellipsis:
	ld hl, 0
	call proof_row
	jr c, pdr_marker
	ld b, a
	ld de, PVW_GUTTER
	call proof_ellipsis
pdr_marker:
	ld a, (PVW_OLD + 1)
	or a
	jr z, pdr_by
	ld hl, 0
	call proof_row
	call nc, far_ui_marker
pdr_by:
	ld a, (PVW_G)
	ld l, a
	ld h, 0
	call proof_row
	jr c, pdr_subs
	ld (PVW_ROWA), a
	call proof_by_row
pdr_subs:
	xor a
	ld (PVW_TEMP), a
pdr_sub:
	ld a, (PVW_TEMP)
	ld hl, PVW_N
	cp (hl)
	jp nc, pdr_keys
	ld a, (PVW_G)
	ld l, a
	ld h, 0
	inc hl
	ld a, (PVW_TEMP)
	ld e, a
	ld d, 0
	add hl, de
	call proof_row
	jr c, pdr_next
	ld (PVW_ROWA), a
	call proof_sub_row
pdr_highlight:
	ld a, (PVW_OLD + 1)
	or a
	jr nz, pdr_next
	ld a, (PVW_TEMP)
	ld hl, PVW_OLD
	cp (hl)
	jr nz, pdr_next
	ld a, (PVW_ROWA)
	call far_ui_invert_row
pdr_next:
	ld hl, PVW_TEMP
	inc (hl)
	jp pdr_sub
pdr_pending:
	xor a
	ld (PVW_RIGHT + 1), a
	ld hl, PVW_FLAGS
	bit 1, (hl)
	call nz, proof_busy_text
	ld hl, PVW_RIGHT
	call proof_title
pdr_keys:
	ld hl, STG_PR_KEYS
	jp far_ui_soft_keys

; In: PVW_TEMP = a subgoal, PVW_ROWA = its screen row. Draws its number and its statement fitted to one line, or the
; ellipsis alone for one the store does not hold. Destroys AF BC DE HL IX.
proof_sub_row:
	ld a, (PVW_TEMP)
	inc a
	ld l, a
	ld h, 0
	ld de, FM_SCRATCH
	call app_dec16
	ld a, UI_FONT_CH_2E
	ld (de), a
	inc de
	xor a
	ld (de), a
	ld hl, FM_SCRATCH
	ld de, 1
	ld a, (PVW_ROWA)
	ld b, a
	call far_ui_text
	ld a, (PVW_TEMP)
	ld hl, PVW_TAKEN
	cp (hl)
	jr nc, psr_ellipsis
	ld hl, PVW_INSTORE
	add a, (hl)
	call proof_fm_index
	call far_fm_select
	ld a, (PVW_ROWA)
	ld l, a
	ld h, 0
	ld a, (PVW_INDENT)
	inc a
	ld e, a
	ld a, PVW_TEXT + 1
	sub e
	ld d, a
	ld a, (PVW_ROWA)
	ld b, a
	inc a
	ld c, a
	jp far_fm_draw
psr_ellipsis:
	ld a, (PVW_INDENT)
	inc a
	ld e, a
	ld d, 0
	ld a, (PVW_ROWA)
	ld b, a
	jp proof_ellipsis

; In: PVW_ROWA = the screen row of the by row. Draws it. Destroys AF BC DE HL IX.
proof_by_row:
	call proof_by_text
	ld a, (PVW_ROWA)
	ld b, a
	ld c, 0
	jp far_ui_list_row

; Out: zero flag set when the frame shows the view's rows: the settled view, or the view F1 is fitting again, whose
; rows stay as they were. Destroys AF.
proof_body:
	ld a, (PVW_PHASE)
	or a
	ret z
	cp PH_FIT
	jr z, pbd_fit
pbd_pending:
	or 1
	ret
pbd_fit:
	ld ix, (PVW_FRAME)
	ld a, (ix + 8)
	and PVW_MODE
	cp PVW_MODE
	ret z
	jr pbd_pending

; Writes the right text of the busy title into PVW_RIGHT after the mark at PVW_RIGHT: a space and the ellipsis.
; Destroys A.
proof_busy_text:
	ld a, UI_FONT_CH_20
	ld (PVW_RIGHT + 1), a
	ld a, UI_FONT_CH_2026
	ld (PVW_RIGHT + 2), a
	xor a
	ld (PVW_RIGHT + 3), a
	ret

; In: HL = the right text. Draws the title: the theorem's label cut to the room the text leaves, then the text.
proof_title:
	push hl
	ld ix, (PVW_FRAME)
	ld l, (ix + 2)
	ld h, (ix + 3)
	ld de, FM_SCRATCH + 64
	call list_label_text
	or a
	jr z, ptt_label
	xor a
	ld (FM_SCRATCH + 64), a
ptt_label:
	pop hl
	push hl
	call list_room
	ld hl, FM_SCRATCH + 64
	ld de, FM_SCRATCH + 128
	ld b, LIST_LABEL_MAX + 2
	call far_ui_truncate
	pop de
	ld hl, FM_SCRATCH + 128
	jp far_ui_title

; In: HL = a display row. Out: carry clear and A = its screen row when it is inside the window, else carry set.
; Destroys BC DE HL.
proof_row:
	ld de, (PVW_OLD + 2)
	or a
	sbc hl, de
	inc hl
	ld a, h
	or a
	jr nz, prw_out
	ld a, l
	or a
	jr z, prw_out
	cp PVW_WINDOW + 1
	jr nc, prw_out
	or a
	ret
prw_out:
	scf
	ret

; In: DE = x, B = the screen row. Draws the ellipsis alone there.
proof_ellipsis:
	ld a, UI_FONT_CH_2026
	ld (FM_SCRATCH), a
	xor a
	ld (FM_SCRATCH + 1), a
	ld hl, FM_SCRATCH
	jp far_ui_text

; Out: HL = the by row's left text and DE = its right text, built in FM_SCRATCH and PVW_RIGHT.
proof_by_text:
	ld hl, (PVW_BY)
	bit 7, h
	jr nz, pib_hypothesis
	push hl
	ld de, FM_SCRATCH + 64
	call list_label_text
	or a
	jr z, pbt_label
	xor a
	ld (FM_SCRATCH + 64), a
pbt_label:
	pop hl
	call proof_mark
	ld (PVW_RIGHT), a
	xor a
	ld (PVW_RIGHT + 1), a
	ld hl, PVW_RIGHT
	call list_room
	ld hl, proof_by
	ld de, FM_SCRATCH + 128
	call app_strcpy
	dec de
	ld hl, FM_SCRATCH + 64
	call app_strcpy
	ld hl, FM_SCRATCH + 128
	ld de, FM_SCRATCH + 192
	ld b, LIST_LABEL_MAX + 8
	call far_ui_truncate
	ld hl, FM_SCRATCH + 192
	ld de, PVW_RIGHT
	ret
pib_hypothesis:
	res 7, h
	push hl
	ld hl, proof_by_hyp
	ld de, FM_SCRATCH + 128
	call app_strcpy
	dec de
	pop hl
	call app_dec16
	xor a
	ld (de), a
	ld (PVW_RIGHT), a
	ld hl, FM_SCRATCH + 128
	ld de, PVW_RIGHT
	ret

; In: HL = an assertion number. Out: A = the glyph of its mark: unchecked unless the status table is this
; library's and has a value for it. Destroys all.
proof_mark:
	ld b, 0
	ld a, (PVW_TABLE)
	or a
	jr z, pmv_glyph
	call store_get
	or a
	jr z, pmv_glyph
	ld b, 0
pmv_glyph:
	ld c, b
	ld b, 0
	ld hl, list_marks
	add hl, bc
	ld a, (hl)
	ret

; Sets PVW_TABLE to 1 when the status table is this library's, else 0. Destroys all.
proof_table:
	xor a
	ld (PVW_TABLE), a
	call far_lib_assertion_count
	ret nz
	push hl
	call proof_crc
	pop bc
	or a
	ret nz
	ld hl, (APP_CRC)
	ld de, (APP_CRC + 2)
	call store_has
	or a
	ret nz
	inc a
	ld (PVW_TABLE), a
	ret

; In: A:HL = a count, DE = where to write. Writes its digits as glyph codes, no terminator, "99999+" past 99999.
; Out: DE = the address after the last. Destroys AF BC HL.
proof_dec24:
	cp 2
	jr nc, pd24_cap
	or a
	jr z, pd24_plain
	push hl
	ld bc, 86A0h
	or a
	sbc hl, bc
	pop hl
	jr nc, pd24_cap
	ld bc, 5536
	add hl, bc
	ld bc, -10000
	call dec_digit
	dec de
	ld a, (de)
	add a, 6
	ld (de), a
	inc de
	ld bc, -1000
	call dec_digit
	ld bc, -100
	call dec_digit
	ld bc, -10
	call dec_digit
	ld a, l
	add a, UI_FONT_CH_30
	ld (de), a
	inc de
	ret
pd24_plain:
	jp app_dec16
pd24_cap:
	ld b, 5
pd24_nine:
	ld a, UI_FONT_CH_39
	ld (de), a
	inc de
	djnz pd24_nine
	ld a, UI_FONT_CH_2B
	ld (de), a
	inc de
	ret

proof_by:
	.db UI_FONT_CH_62, UI_FONT_CH_79, UI_FONT_CH_20, 0
proof_by_hyp:
	.db UI_FONT_CH_62, UI_FONT_CH_79, UI_FONT_CH_20, UI_FONT_CH_68, UI_FONT_CH_79, UI_FONT_CH_70, UI_FONT_CH_20, 0
#endif

; The sections screen's draw (screen_sections.inc says what it draws and reads): the whole frame, or after a
; key that moved the cursor by one only the rows that changed.

#ifdef LIBRARY
; In: HL = the frame.
sections_draw:
	inc hl
	ld a, (hl)
	ld (SX_STAGE), a
	inc hl
	ld e, (hl)
	inc hl
	ld d, (hl)
	ld (SX_CUR), de
	inc hl
	ld e, (hl)
	inc hl
	ld d, (hl)
	ld (SX_TOP), de
	ld (SX_I), de
	ld a, (scr_patch)
	or a
	jr nz, sd_part
	call far_ui_clear
	ld hl, sections_block
	ld bc, SECTIONS_BLOCK_SIZE
	call app_stage_block
	call sections_title
	xor a
	ld (SX_ROW), a
sd_row:
	ld hl, (SX_I)
	ld de, (SX_N)
	or a
	sbc hl, de
	jr nc, sd_keys
	call sections_row
	ld hl, (SX_I)
	inc hl
	ld (SX_I), hl
	ld hl, SX_ROW
	inc (hl)
	ld a, (hl)
	cp SX_ROWS
	jr c, sd_row
sd_keys:
	ld hl, STG_SX_KEYS
	jp far_ui_soft_keys

; The draw after a key that moved the cursor by one: scr_patch is not 0, and SX_OLD and SX_CASE are the
; key's. The frame buffer holds the frame drawn last.
sd_part:
	ld hl, sections_block
	ld bc, SECTIONS_BLOCK_SIZE
	call app_stage_block
	ld a, (SX_OLD)
	inc a
	call far_ui_invert_row
	ld a, (SX_CASE)
	or a
	jr nz, sd_scroll
	ld hl, (SX_CUR)
	ld de, (SX_TOP)
	or a
	sbc hl, de
	ld a, l
	inc a
	call far_ui_invert_row
	jr sd_head
sd_scroll:
	ld c, 0
	ld b, SX_ROWS - 1
	cp SX_DOWN
	jr z, sd_shift
	inc c
	ld b, 0
sd_shift:
	ld a, b
	ld (SX_ROW), a
	ld a, 1
	ld b, SX_ROWS
	call far_ui_shift_rows
	ld hl, (SX_TOP)
	ld a, (SX_ROW)
	ld e, a
	ld d, 0
	add hl, de
	ld (SX_I), hl
	call sections_row
sd_head:
	xor a
	ld b, 1
	call far_ui_clear_rows
	jp sections_title

; Draws the title bar: the stage's name cut to the room "cursor/count" leaves.
sections_title:
	ld hl, (SX_CUR)
	inc hl
	ld de, SX_RIGHT
	call app_dec16
	ld a, UI_FONT_CH_2F
	ld (de), a
	inc de
	ld hl, (SX_N)
	call app_dec16
	xor a
	ld (de), a
	ld a, (SX_STAGE)
	call stage_strings
	ld de, SX_NAME
	call app_strcpy
	ld hl, SX_RIGHT
	call list_room
	ld hl, SX_NAME
	ld d, h
	ld e, l
	ld b, LIST_NAME_SIZE
	call far_ui_truncate
	ld hl, SX_NAME
	ld de, SX_RIGHT
	jp far_ui_title

; Draws the row SX_ROW + 1 for the title SX_I: its depth less one in spaces, at most SX_INDENT_MAX, then
; its first SX_TEXT_MAX characters, cut to the row; empty when the reader refuses the title.
sections_row:
	ld hl, (SX_I)
	ld de, FM_SCRATCH
	call far_lib_title
	ld de, SX_TEXT
	or a
	jr nz, sr_blank
	ld a, c
	sub 1
	jr nc, sr_depth
	xor a
sr_depth:
	cp SX_INDENT_MAX + 1
	jr c, sr_indent
	ld a, SX_INDENT_MAX
sr_indent:
	ld c, a
	ld a, b
	cp SX_TEXT_MAX + 1
	jr c, sr_pad
	ld a, SX_TEXT_MAX
sr_pad:
	ld (SX_LEN), a
	ld a, c
	ld (SX_PAD), a
	ld a, (SX_LEN)
	cp SX_WINDOW + 1
	jr c, sr_build
	ld a, SX_WINDOW
sr_build:
	ld b, a
	ld (SX_USED), a
	ld de, SX_TEXT
	ld a, (SX_PAD)
	ld c, a
	or a
	jr z, sr_text
sr_space:
	ld a, UI_FONT_CH_20
	ld (de), a
	inc de
	dec c
	jr nz, sr_space
sr_text:
	ld hl, FM_SCRATCH
	call ll_glyph
	call sr_cut
	ld a, (SX_USED)
	ld b, a
	ld a, (SX_LEN)
	cp b
	jr z, sr_row
	ld hl, SX_TEXT
sr_end:
	ld a, (hl)
	inc hl
	or a
	jr nz, sr_end
	dec hl
	dec hl
	ld a, (hl)
	cp UI_FONT_CH_2026
	jr z, sr_row
	ld a, (SX_LEN)
	jr sr_build
sr_blank:
	xor a
	ld (de), a
	call sr_cut
sr_row:
	ld hl, (SX_I)
	ld de, (SX_CUR)
	or a
	sbc hl, de
	ld c, 0
	jr nz, sr_draw
	inc c
sr_draw:
	ld a, (SX_ROW)
	inc a
	ld b, a
	ld hl, SX_TEXT
	ld de, STG_SX_NONE
	jp far_ui_list_row

sr_cut:
	ld hl, SX_TEXT
	ld d, h
	ld e, l
	ld b, SX_TEXT_SIZE
	ld c, SX_ROW_WIDTH
	jp far_ui_truncate
#endif

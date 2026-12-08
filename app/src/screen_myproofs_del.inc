; Del on the My proofs screen and the question it asks, on the Try page. The question is a mode of the screen: bit 0 of the
; frame's byte 5, with the variable's number in bytes 3 and 4, its length in bytes 6 and 7 and the sum word of its header in
; bytes 8 and 9, as ts_del_note gave them. Every other byte of the question is the list's, and a power down keeps it.
; ts_delete is called from exactly one place in the app, the F1 of the question (mpa_yes), with the frame's number, length and
; sum word and nothing else.
;
; myp_del     in: IX = the frame, E = the cursor's row. Out: A = the key's answer. An archived row pushes the notice
;             TYT_DEL_ARCHIVED and a foreign one in RAM TYT_DEL_FOREIGN, as NOTICE_TRY frames beside the Try screen's. Any other
;             row asks ts_del_note: any refusal of it (the variable is absent, under 16 bytes or archived since the list was built) pushes
;             TYT_DEL_CHANGED, else the frame takes
;             the length and the sum word and the mode, and the answer is SCR_REDRAW.
; myp_ask     in: A = the key, IX = the frame, in the question. F5, ENTER and CLEAR are No: the mode and bytes 6 to 9 go back to
;             0 and the answer is SCR_REDRAW, the list as it was. F1 is Yes: the mode goes back first, then ts_delete. Deleted:
;             myp_enter lists again, the cursor on the row that followed (or the last), and the answer is SCR_REDRAW. Refused:
;             TYT_DEL_CHANGED is pushed over the list, which the shell lists again when the notice closes. Every other key
;             answers SCR_STAY and draws nothing.
; mp_unask    in: IX = the frame. Puts the mode back to the list and clears bytes 6 to 9. Destroys A.
; myp_draw_ask in: MP_FRAME = the frame, which it loads into IX; it copies its own strings to MP_TEXT. Draws the title "Delete" with no right text, "Delete this proof?" on row 2,
;             the cursor row's left text, cut to the notice's width, on row 3 and its right text on row 4, centred, and the keys
;             Yes and No.

MP_ASK_WIDTH	.equ 94

#if (TYT_DEL_FOREIGN - TYT_DEL_ARCHIVED) != 1 || (TYT_DEL_CHANGED - TYT_DEL_FOREIGN) != 1
 .error "myp_del counts the delete notices from TYT_DEL_ARCHIVED"
#endif

myp_del:
	ld l, e
	ld h, 0
	add hl, hl
	add hl, hl
	ld de, MP_TABLE
	add hl, de
	ld e, (hl)
	inc hl
	ld d, (hl)
	inc hl
	ld a, (hl)
	ld c, TYT_DEL_ARCHIVED
	bit 2, a
	jr nz, mpd_notice
	inc c
	and 3
	cp 3
	jr z, mpd_notice
	ex de, hl
	push ix
	call ts_del_note
	pop ix
	jr c, mpd_changed
	ld (ix + 6), c
	ld (ix + 7), b
	ld (ix + 8), e
	ld (ix + 9), d
	set 0, (ix + 5)
	ld a, SCR_REDRAW
	ret
mpd_changed:
	ld c, TYT_DEL_CHANGED
mpd_notice:
	ld b, NOTICE_TRY
	ld a, KIND_NOTICE
	jp tyf_push

myp_ask:
	cp KEY_F1
	jr z, mpa_yes
	cp KEY_F5
	jr z, mpa_no
	cp KEY_ENTER
	jr z, mpa_no
	cp KEY_CLEAR
	jr z, mpa_no
	ld a, SCR_STAY
	ret
mpa_no:
	call mp_unask
	ld a, SCR_REDRAW
	ret
mpa_yes:
	ld l, (ix + 3)
	ld h, (ix + 4)
	ld c, (ix + 6)
	ld b, (ix + 7)
	ld e, (ix + 8)
	ld d, (ix + 9)
	call mp_unask
	push ix
	call ts_delete
	pop hl
	jr c, mpa_refused
	call myp_enter
	ld a, SCR_REDRAW
	ret
mpa_refused:
	ld c, TYT_DEL_CHANGED
	ld b, NOTICE_TRY
	ld a, KIND_NOTICE
	jp tyf_push

mp_unask:
	ld a, (ix + 5)
	and $80
	ld (ix + 5), a
	xor a
	ld (ix + 6), a
	ld (ix + 7), a
	ld (ix + 8), a
	ld (ix + 9), a
	ret

myp_draw_ask:
	ld hl, mpa_block
	ld de, MP_TEXT
	ld bc, MPA_BLOCK_SIZE
	ldir
	ld hl, MP_STR_DELETE
	ld de, MPA_STR_BLANK
	call tyf_ui_title
	ld ix, (MP_FRAME)
	ld a, (ix + 1)
	ld (MP_I), a
	call mp_row_text
	ld hl, MP_STR_ASK
	ld b, 2
	call tyf_ui_text_centered
	ld hl, MR_LABEL
	ld de, MR_CUT
	ld b, LIST_LABEL_MAX + 2
	ld c, MP_ASK_WIDTH
	call tyf_ui_truncate
	ld hl, MR_CUT
	ld b, 3
	call tyf_ui_text_centered
	ld hl, MR_RIGHT
	ld b, 4
	call tyf_ui_text_centered
	ld hl, MP_KEYS_ASK
	jp tyf_ui_soft_keys

; The question's strings, which every draw of it copies to MP_TEXT in place of the list's.
mpa_block:
mab_delete:
	.db UI_FONT_CH_44, UI_FONT_CH_65, UI_FONT_CH_6C, UI_FONT_CH_65, UI_FONT_CH_74, UI_FONT_CH_65, 0
mab_ask:
	.db UI_FONT_CH_44, UI_FONT_CH_65, UI_FONT_CH_6C, UI_FONT_CH_65, UI_FONT_CH_74, UI_FONT_CH_65, UI_FONT_CH_20, UI_FONT_CH_74, UI_FONT_CH_68, UI_FONT_CH_69, UI_FONT_CH_73, UI_FONT_CH_20, UI_FONT_CH_70, UI_FONT_CH_72, UI_FONT_CH_6F, UI_FONT_CH_6F, UI_FONT_CH_66, UI_FONT_CH_3F, 0
mab_yes:
	.db UI_KEY_FONT_CH_59, UI_KEY_FONT_CH_65, UI_KEY_FONT_CH_73, 0
mab_no:
	.db UI_KEY_FONT_CH_4E, UI_KEY_FONT_CH_6F, 0
mab_blank:
	.db 0
mab_keys:
	.dw MPA_STR_YES, MPA_STR_BLANK, MPA_STR_BLANK, MPA_STR_BLANK, MPA_STR_NO
mpa_block_end:
MP_STR_DELETE	.equ MP_TEXT + (mab_delete - mpa_block)
MP_STR_ASK	.equ MP_TEXT + (mab_ask - mpa_block)
MPA_STR_YES	.equ MP_TEXT + (mab_yes - mpa_block)
MPA_STR_NO	.equ MP_TEXT + (mab_no - mpa_block)
MPA_STR_BLANK	.equ MP_TEXT + (mab_blank - mpa_block)
MP_KEYS_ASK	.equ MP_TEXT + (mab_keys - mpa_block)
MPA_BLOCK_SIZE	.equ mpa_block_end - mpa_block
#if MPA_BLOCK_SIZE > (APP_LIST - APP_BUF)
 .error "the My proofs question's strings are longer than the bytes before APP_LIST"
#endif

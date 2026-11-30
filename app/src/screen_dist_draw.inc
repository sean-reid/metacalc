; The Dist screen's draw (screen_dist.inc says what it draws, what it reads and writes, its stack and its cost). The routines
; destroy AF BC DE HL and IX, and return with interrupts as they were.
; dist_draw   in: HL = the frame. The full draw, or the partial one when scr_patch is not 0.
; dist_title  Draws the title bar. dist_open describes the assertion, out: A = the reader's status.
; dist_seek   in: HL = a row, with dist_open done. Points the walk at the first pair of the row, or of row 23 past the table.
; dist_rowend in: DV_ROW as dist_seek left it. Sets the pairs left to the pairs of the row dist_seek started at, when under 23.
; dist_note   in: HL = the row dist_walk has just started, in count mode. Writes the table's entry for it; the walk's end writes
;             entry [rows] with it.
; dist_count  The enter's walk: the whole list, nothing drawn, the table written. dist_walk is the walk from where dist_seek
;             left it, in draw mode. out of both: A = the reader's status, NZ when not 0.
; dist_next   out: DV_IDA and DV_IDB the next pair, a run read when the last is taken. dist_token reads a symbol's codes.
; dist_ink    Draws the pair just placed. Out of the three: A = the reader's status, NZ when not 0.

#ifdef LIBRARY
; In: HL = the frame.
dist_draw:
	push hl
	pop ix
	ld l, (ix + 2)
	ld h, (ix + 3)
	ld (DV_ASSERT), hl
	ld l, (ix + 4)
	ld h, (ix + 5)
	ld (DV_TOP), hl
	ld a, (scr_patch)
	or a
	jr nz, dsd_part
dsd_full:
	call far_ui_clear
	ld hl, dist_block
	ld bc, DIST_BLOCK_SIZE
	call app_stage_block
	call dist_open
	ld (DV_ST), a
	call dist_title
	ld a, (DV_ST)
	or a
	jr nz, dsd_keys
	ld hl, (DV_NPAIRS)
	ld a, h
	or l
	jr nz, dsd_rows
	ld hl, STG_DV_NONE
	ld b, 3
	call far_ui_text_centered
	jr dsd_keys
dsd_rows:
	xor a
	ld (DV_SKIP), a
	ld a, DIST_ROWS
	ld (DV_STOP), a
	ld a, 1
	ld (DV_MODE), a
	ld hl, (DV_TOP)
	call dist_seek
	call dist_walk
dsd_keys:
	ld hl, STG_DV_KEYS
	jp far_ui_soft_keys

; The draw after a key that moved the first row by one: DV_NOTE is the direction and the frame buffer holds
; the frame drawn last. A refused read draws everything instead.
dsd_part:
	ld hl, dist_block
	ld bc, DIST_BLOCK_SIZE
	call app_stage_block
	call dist_open
	jr nz, dsd_again
	ld a, (DV_NOTE)
	cp DIST_UP
	jr z, dsp_up
	ld c, 0
	ld a, DIST_ROWS - 1
	ld (DV_SKIP), a
	ld a, DIST_ROWS
	jr dsp_set
dsp_up:
	ld c, 1
	xor a
	ld (DV_SKIP), a
	inc a
dsp_set:
	ld (DV_STOP), a
	ld a, 1
	ld b, DIST_ROWS
	call far_ui_shift_rows
	ld a, 1
	ld (DV_MODE), a
	ld a, (DV_SKIP)
	ld e, a
	ld d, 0
	ld hl, (DV_TOP)
	add hl, de
	call dist_seek
	call dist_rowend
	call dist_walk
	ret z
dsd_again:
	xor a
	ld (scr_patch), a
	jp dsd_full

; Builds the title and draws it: the label, cut to the room "dv N" leaves, and "dv N" on the right, or
; nothing on the right when DV_ST is not 0.
dist_title:
	ld hl, (DV_ASSERT)
	ld de, DV_LABEL
	call list_label_text
	or a
	jr z, dst_label
	xor a
	ld (DV_LABEL), a
dst_label:
	ld de, DV_RIGHT
	xor a
	ld (de), a
	ld a, (DV_ST)
	or a
	jr nz, dst_cut
	ld hl, dist_block
	call app_strcpy
	dec de
	ld hl, (DV_NPAIRS)
	call app_dec16
	xor a
	ld (de), a
dst_cut:
	ld hl, DV_RIGHT
	call list_room
	ld hl, DV_LABEL
	ld de, DV_CUT
	ld b, LIST_LABEL_MAX + 2
	call far_ui_truncate
	ld hl, DV_CUT
	ld de, DV_RIGHT
	jp far_ui_title

; Describes the assertion DV_ASSERT: DV_NPAIRS, DV_PTR, the comma's glyph code and its width DV_WC.
; Out: A = the reader's status, NZ when not 0.
dist_open:
	ld a, UI_FONT_CH_2C
	ld (DV_COMMA), a
	xor a
	ld (DV_COMMA + 1), a
	ld hl, (DV_ASSERT)
	call far_lib_record
	or a
	ret nz
	ld hl, (lr_dnpairs)
	ld (DV_NPAIRS), hl
	ld hl, (lr_dpairs)
	ld (DV_PTR), hl
	ld a, (lr_dpairs + 2)
	ld (DV_PTR + 2), a
	ld hl, DV_COMMA
	call far_ui_text_width
	ld (DV_WC), hl
	xor a
	ret


; Starts the walk at the first pair of row HL when that row is in the table, else of the last row in it, with
; DV_ROW one before the row it starts at. Needs DV_NPAIRS and DV_PTR from dist_open.
dist_seek:
	ld a, h
	or a
	jr nz, dsk_past
	ld a, l
	cp DIST_TABLE_ROWS
	jr c, dsk_row
dsk_past:
	ld hl, DIST_TABLE_ROWS - 1
dsk_row:
	push hl
	add hl, hl
	ld de, DV_TABLE
	add hl, de
	ld e, (hl)
	inc hl
	ld d, (hl)
	ld hl, (DV_NPAIRS)
	or a
	sbc hl, de
	ld (DV_LEFT), hl
	ld h, d
	ld l, e
	xor a
	add hl, hl
	rla
	ld de, (DV_PTR)
	add hl, de
	ld (DV_PTR), hl
	ld hl, DV_PTR + 2
	adc a, (hl)
	ld (hl), a
	pop hl
	dec hl
	ld (DV_ROW), hl
	xor a
	ld (DV_BUFN), a
	ld hl, DIST_WIDTH
	ld (DV_LW), hl
	ret

; Sets the pairs left to the pairs of the row dist_seek started at, when that row is under 23: the table's next entry
; less its own. A later row keeps the pairs left dist_seek set.
dist_rowend:
	ld hl, (DV_ROW)
	inc hl
	ld a, l
	cp DIST_TABLE_ROWS - 1
	ret nc
	add hl, hl
	ld de, DV_TABLE
	add hl, de
	ld e, (hl)
	inc hl
	ld d, (hl)
	inc hl
	ld a, (hl)
	inc hl
	ld h, (hl)
	ld l, a
	or a
	sbc hl, de
	ld (DV_LEFT), hl
	ret

; Notes in the table the index of the pair just taken as the first of row HL, for the rows the table holds.
dist_note:
	ld a, h
	or a
	ret nz
	ld a, l
	cp DIST_TABLE_ROWS
	ret nc
	add hl, hl
	ld de, DV_TABLE
	add hl, de
	ex de, hl
	ld hl, (DV_NPAIRS)
	ld bc, (DV_LEFT)
	or a
	sbc hl, bc
	ld a, (DV_BUFN)
	ld c, a
	ld b, 0
	or a
	sbc hl, bc
	dec hl
	ex de, hl
	ld (hl), e
	inc hl
	ld (hl), d
	ret

; Places every pair as mcglyph's place does, a pair being its two tokens, a comma and 2 columns wide, 3
; columns after the one before it on a row, from the pair dist_count or dist_seek has set up. With DV_MODE 0
; it draws nothing, notes where each of the first DIST_TABLE_ROWS rows starts and leaves the last row's number
; in DV_ROW, FFFFh for no pair. With DV_MODE 1 it draws each pair of the rows DV_TOP + DV_SKIP to DV_TOP +
; DV_STOP - 1 as it places it and stops when the pairs left are taken or at the first pair of the next row. Out: A = the
; reader's status, NZ when not 0.
dist_count:
	ld hl, (DV_NPAIRS)
	ld (DV_LEFT), hl
	ld hl, 0FFFFh
	ld (DV_ROW), hl
	xor a
	ld (DV_BUFN), a
dist_walk:
dsw_next:
	ld hl, (DV_LEFT)
	ld a, (DV_BUFN)
	or h
	or l
	jp z, dsw_done
	call dist_next
	ret nz
	xor a
	ld (DV_BIG), a
	ld a, (DV_IDA)
	call dist_token
	ret nz
	ld (DV_WA), hl
	ld a, (DV_MODE)
	or a
	jr z, dsw_second
	ld a, (DV_BIG)
	or a
	jr nz, dsw_second
	inc bc
	ld hl, FM_SCRATCH
	ld de, DV_COPY
	ldir
dsw_second:
	ld a, (DV_IDB)
	call dist_token
	ret nz
	ld de, (DV_WA)
	add hl, de
	ld de, (DV_WC)
	add hl, de
	inc hl
	inc hl
	ex de, hl
	ld hl, (DV_ROW)
	inc hl
	ld a, h
	or l
	jr z, dsw_new
	ld hl, (DV_LW)
	inc hl
	inc hl
	inc hl
	ld (DV_X), hl
	add hl, de
	ld bc, DIST_WIDTH + 1
	or a
	sbc hl, bc
	jr nc, dsw_new
	ld hl, (DV_X)
	add hl, de
	ld (DV_LW), hl
	jr dsw_placed
dsw_new:
	ld hl, (DV_ROW)
	inc hl
	ld (DV_ROW), hl
	ld a, (DV_MODE)
	or a
	jr nz, dsw_start
	push de
	call dist_note
	pop de
dsw_start:
	ld hl, 0
	ld (DV_X), hl
	ld (DV_LW), de
dsw_placed:
	ld a, (DV_MODE)
	or a
	jp z, dsw_next
	ld hl, (DV_ROW)
	ld de, (DV_TOP)
	or a
	sbc hl, de
	jp c, dsw_next
	ld a, h
	or a
	jr nz, dsw_done
	ld a, l
	ld hl, DV_STOP
	cp (hl)
	jr nc, dsw_done
	ld hl, DV_SKIP
	cp (hl)
	jp c, dsw_next
	inc a
	ld (DV_TR), a
	call dist_ink
	ret nz
	jp dsw_next
dsw_done:
	ld a, (DV_MODE)
	or a
	jr nz, dsw_ok
	ld hl, 0FFFFh
	ld (DV_LEFT), hl
	ld hl, (DV_ROW)
	inc hl
	call dist_note
dsw_ok:
	xor a
	ret

; Out: DV_IDA and DV_IDB = the next pair of the record, read DIST_RUN at a time into DV_BUF; A = the
; reader's status, NZ when not 0.
dist_next:
	ld a, (DV_BUFN)
	or a
	jr nz, dsn_take
	ld hl, (DV_LEFT)
	ld bc, DIST_RUN
	or a
	sbc hl, bc
	jr nc, dsn_run
	ld bc, (DV_LEFT)
	ld hl, 0
dsn_run:
	ld (DV_LEFT), hl
	ld a, c
	ld (DV_BUFN), a
	add a, a
	ld c, a
	ld b, 0
	push bc
	ld de, DV_BUF
	ld hl, (DV_PTR)
	ld a, (DV_PTR + 2)
	call far_lib_read
	pop bc
	or a
	ret nz
	ld hl, (DV_PTR)
	ld a, (DV_PTR + 2)
	add hl, bc
	adc a, 0
	ld (DV_PTR), hl
	ld (DV_PTR + 2), a
	ld hl, DV_BUF
	ld (DV_BUFP), hl
dsn_take:
	ld hl, (DV_BUFP)
	ld a, (hl)
	ld (DV_IDA), a
	inc hl
	ld a, (hl)
	ld (DV_IDB), a
	inc hl
	ld (DV_BUFP), hl
	ld hl, DV_BUFN
	dec (hl)
	xor a
	ret


; In: A = a symbol. Out: FM_SCRATCH = its glyph codes ended by 0, HL = their width in pixels, BC = their count, A =
; the reader's status, NZ when not 0, with HL and BC undefined. A token of DIST_COPY_SIZE codes or more sets DV_BIG.
dist_token:
	ld de, FM_SCRATCH
	call far_lib_glyph
	or a
	ret nz
	ld a, b
	cp DIST_COPY_SIZE
	jr c, dtk_end
	ld a, 1
	ld (DV_BIG), a
dtk_end:
	ld hl, FM_SCRATCH
	ld c, b
	ld b, 0
	add hl, bc
	ld (hl), 0
	push bc
	ld hl, FM_SCRATCH
	call far_ui_text_width
	pop bc
	xor a
	ret

; Draws the pair DV_IDA, DV_IDB at x DV_X on text row DV_TR: the first token, the comma one column on and the
; second token one column after it. The first token comes from DV_COPY, and the second from FM_SCRATCH, where
; dist_token left it. When DV_BIG is set both are read again. Out: A = the reader's status, NZ when not 0.
dist_ink:
	ld hl, DV_COPY
	ld a, (DV_BIG)
	or a
	jr z, dik_first
	ld a, (DV_IDA)
	call dist_token
	ret nz
	ld hl, FM_SCRATCH
dik_first:
	ld de, (DV_X)
	inc de
	ld a, (DV_TR)
	ld b, a
	call far_ui_text
	inc de
	ld hl, DV_COMMA
	ld a, (DV_TR)
	ld b, a
	call far_ui_text
	inc de
	ld (DV_X), de
	ld a, (DV_BIG)
	or a
	jr z, dik_second
	ld a, (DV_IDB)
	call dist_token
	ret nz
dik_second:
	ld hl, FM_SCRATCH
	ld de, (DV_X)
	ld a, (DV_TR)
	ld b, a
	call far_ui_text
	xor a
	ret
dist_end:
#endif

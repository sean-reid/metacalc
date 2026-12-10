; The Try screen's partial draws (screen_try.inc has the rule). try_draw sends here when scr_patch is not 0, with TY_FRAME
; set, TY_NHYPS the length the key stored and the frame buffer holding what this screen drew last. The key's values are
; the same for both views, over the cursor and first shown bytes of the frame's view (tpp_at). Every case leaves the frame
; buffer as the full draw would, and the blit sends the rows written. The key's values:
;   1 to 4      the cursor moved inside the page; the value less 1 is the old cursor's row in the page. The old and the new
;               cursor's rows are inverted in place (ui_invert_row), the same scanlines the full draw inverts, so no
;               row is laid out again. Rows written: those two.
;   TYP_LIST    the first row shown moved by a page or more: the list's rows are cleared and drawn again.
;   TYP_SCROLL  bit 7 and, when the first row shown moved by 1 to 3 rows: bit 6 TYP_DOWN set when it moved up and the rows move
;               down, bits 5 and 4 the number of rows, bits 2 to 0 the row the old cursor's row is in after the move, 1 to 4,
;               or 0 when it left the page. The list's rows are moved by one row that many times (ui_shift_rows), the old
;               cursor's row is inverted back, and the rows that came into view are drawn, each with the cursor when it is
;               the new one: the last rows when the rows moved up, the first when they moved down.
;   TYP_TITLE to TYP_TITLE_ROW  (6 to 10) the scan's, 5 plus the bits of its flags (try_scan_patch, screen_try_list.inc): bit 0
;               row 0 cleared and drawn as the full draw would, with the mark as the block says, bit 1 the candidate list's
;               rows cleared and drawn again (the text of an empty list), bit 2 the row of the entry the slice added, which lies
;               in the window, drawn as try_cands draws it. Bit 0 comes first when both are set. They write APP_STAGE's data (R)
;               and APP_BUF, and need TY_FRAME and the frame's rows byte.
;   TYP_TREE to TYP_TREE_TITLE + 5  ($10 to $15 and $30 to $35) the Tree view's idle patch (screen_try_tree.inc): the row $10 less the
;               value, row 0 to 5 of the window, cleared and drawn again with its formula, and with $20 added the title's row too.
;   TYP_TMOVE, TYP_TSCROLL  ($40 to $45 and $51 to $5D) the Tree view's arrows (screen_try_tree_move.inc). The values are tested
;               in the order 6 to 10 (the scan), $10 to $7F (the Tree view), $80 and up (the scroll form), 5, then 1 to 4.
; Only the list's text rows, from 2 plus the goal's rows to 6, are written by the list's cases; the title, the goal, "hyps: N"
; and the keys stay. A drawn row is try_hyp_row's in the Hyps view, with the engine and layout calls it makes for one
; hypothesis, and tcd_row's in the Candidates view, which asks only the reader and the status table.
; In: A = scr_patch. Destroys every register but IY. Interrupts and ports as the caller had them. Stack, the stub's return
; address counted, interrupts off: 16 bytes for the first case on both OSes, and the Hyps view's full draw, 32 on the stub OS
; and 46 on the reference OS, for the others; an interrupt taken adds the handler's frame, the stub OS handler's 4 bytes,
; up to 16 on the reference OS as forced in screen_dist.inc; neither is measured in this screen. Cost on the reference OS at 6 MHz, key to the end of the blit: a move inside the page is about 46,500 T-states
; (7.8 ms), of which the blit of two rows alone is 22,676; a move that scrolls is 120,620 to 237,766; on ring's theorem
; with 12 hypotheses an Up that scrolls is 323,554 and a page Left 320,634, the row coming into view being its heaviest hypothesis.
; In the Candidates view, on a one row goal with 200 candidates, a move inside the page is 45,386 to 45,488 (22,722 to the blit,
; the rest in it), a scroll by a row 124,613, a scroll by a page 222,934, and the idle call that finds a row inside the window
; 150,076 to 194,666 to the end of the blit it asks for. The moves make no engine call; the idle call's own eg_try is the scan's.

TYP_LIST	.equ 5
TYP_TITLE	.equ 6
TYP_AREA	.equ 7
TYP_BOTH	.equ 8
TYP_ROW		.equ 9
TYP_TITLE_ROW	.equ 10
TYP_SCROLL	.equ $80
TYP_DOWN	.equ $40
TYP_COUNT	.equ $30

try_part:
	ld hl, (TY_FRAME)
	ld de, TYF_ROWS
	add hl, de
	ld b, (hl)
	ld c, a
	ld a, b
	ld (TY_ROWS), a
	inc b
	inc b
	ld a, c
	cp TYP_TITLE
	jr c, tpp_old
	cp TYP_TREE
	jp c, try_scan_patch
	cp TYP_SCROLL
	jp c, try_tree_patch
tpp_old:
	cp TYP_LIST
	jr c, tpp_cursor
	ld hl, 0
	ld (APP_STAGE_TAG), hl
	ld hl, (TY_FRAME)
	inc hl
	inc hl
	ld e, (hl)
	inc hl
	ld d, (hl)
	ld (TY_NUM), de
	ld a, (scr_patch)
	cp TYP_LIST
	jr nz, tpp_scroll
	call tpp_area
	call tyf_ui_clear_rows
	call tpp_at
	jp z, try_cands
	call try_hyps_geometry
	jp tyh_rows
tpp_cursor:
	dec a
	add a, b
	push bc
	call tyf_ui_invert_row
	pop bc
	call tpp_at
	ld a, (hl)
	inc hl
	sub (hl)
	add a, b
	jp tyf_ui_invert_row
tpp_scroll:
	call tpp_moved
tpp_shift:
	push af
	call tpp_area
	call tyf_ui_shift_rows
	pop af
	dec a
	jr nz, tpp_shift
	call tpp_area
	ld c, a
	ld a, (scr_patch)
	and 7
	jr z, tpp_new
	dec a
	add a, c
	call tyf_ui_invert_row
tpp_new:
	call tpp_at
	call nz, try_hyps_geometry
	call tpp_moved
	ld b, a
	call tpp_at
	inc hl
	ld c, (hl)
	ld a, (scr_patch)
	and TYP_DOWN
	jr nz, tpp_draw
	ld hl, TY_ROWS
	ld a, TH_ROWS
	sub (hl)
	add a, c
	sub b
	ld c, a
tpp_draw:
	push bc
	call tpp_at
	pop bc
	jp nz, tyh_loop
	jp tcd_part

; Out: HL = the frame's cursor byte of the frame's view, whose first shown is the next byte; Z for the Candidates view.
; Destroys A DE.
tpp_at:
	ld hl, (TY_FRAME)
	ld de, TYF_VIEW
	add hl, de
	ld a, (hl)
	or a
	ld de, TYF_AT - TYF_VIEW
	jr nz, tpa_add
	ld de, TYF_CUR - TYF_VIEW
tpa_add:
	add hl, de
	ret

; Out: A = the list's first text row, B = its rows, C = 0 when the key moved the first shown hypothesis down and the rows
; move up, else not 0. Destroys HL.
tpp_area:
	ld a, (scr_patch)
	and TYP_DOWN
	ld c, a
	ld hl, TY_ROWS
	ld a, TH_ROWS
	sub (hl)
	ld b, a
	ld a, (hl)
	add a, 2
	ret

; Out: A = the rows the first shown moved by, 1 to 3.
tpp_moved:
	ld a, (scr_patch)
	and TYP_COUNT
	rrca
	rrca
	rrca
	rrca
	ret

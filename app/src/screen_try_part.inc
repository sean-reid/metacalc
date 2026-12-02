; The Try screen's partial draws in the Hyps view (screen_try.inc has the rule). try_draw sends here when scr_patch is not 0,
; with TY_FRAME set, TY_NHYPS the count the key stored and the frame buffer holding what this screen drew last. Every case
; leaves the frame buffer as the full draw would, and the blit sends the rows written. The key's values:
;   1 to 4      the cursor moved inside the page; the value less 1 is the old cursor's row in the page. The old and the new
;               cursor's rows are inverted in place (ui_invert_row), the same scanlines the full draw inverts, so no
;               hypothesis is laid out again. Rows written: those two.
;   TYP_LIST    the first shown hypothesis moved by a page or more: the list's rows are cleared and drawn again.
;   TYP_SCROLL  bit 7 and, when the first shown moved by 1 to 3 rows: bit 6 TYP_DOWN set when it moved up and the rows move
;               down, bits 5 and 4 the number of rows, bits 2 to 0 the row the old cursor's row is in after the move, 1 to 4,
;               or 0 when it left the page. The list's rows are moved by one row that many times (ui_shift_rows), the old
;               cursor's row is inverted back, and the rows that came into view are drawn, each with the cursor when it is
;               the new one: the last rows when the rows moved up, the first when they moved down.
; Only the list's text rows, from 2 plus the goal's rows to 6, are written in the last two cases; the title, the goal, "hyps: N"
; and the keys stay. A drawn row is try_hyp_row's, with the engine and layout calls it makes for one hypothesis.
; In: A = scr_patch. Destroys every register but IY. Interrupts and ports as the caller had them. Stack, the stub's return
; address counted, interrupts off: 16 bytes for the first case on both OSes, and the full draw's 32 on the stub OS and 46 on
; the reference OS for the others; an interrupt taken adds the handler's frame, 2 bytes on the stub and at most 10 on the
; reference OS. Cost on the reference OS at 6 MHz from the key's entry to the end of the blit: a move inside the page about
; 45,100 T-states, of which the key 14,200 (two lookups of the workspace by the OS, 11,400), the draw 6,900 and the blit
; of two rows 22,700; a scroll by one row 121,000 for a one row goal and 182,000 for two, a page 118,000 and 179,000; over
; ring's ovmpodxf (12 hypotheses) 236,000 for a scroll that draws a light row and 321,000 for one that draws its first,
; of which the draw is 260,000, the blit of four rows 40,000 and the key 14,400.

TYP_LIST	.equ 5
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
	call try_hyps_geometry
	jp tyh_rows
tpp_cursor:
	dec a
	add a, b
	push bc
	call tyf_ui_invert_row
	pop bc
	ld hl, (TY_FRAME)
	ld de, TYF_AT
	add hl, de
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
	call try_hyps_geometry
	call tpp_moved
	ld b, a
	ld hl, (TY_FRAME)
	ld de, TYF_TOP
	add hl, de
	ld c, (hl)
	ld a, (scr_patch)
	and TYP_DOWN
	jp nz, tyh_loop
	ld hl, TY_ROWS
	ld a, TH_ROWS
	sub (hl)
	add a, c
	sub b
	ld c, a
	jp tyh_loop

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

; The arrows of the Tree view (screen_try_tree.inc has the view): the model's Cursor::go(len, key, 6) over frame bytes 14 and 15,
; with the number of rows from eg_counts, and the partial draws that follow. The move is tya_go's (screen_try_key.inc), which
; moves the cursor byte and the first shown byte after it for a length and a page; its own patch is not used.
;
; The key (tyk_tree_arrow). In: C = the key, TY_FRAME. A move that keeps the first row shown stores TYP_TMOVE + the old
; cursor's row of the window, 0 to 5, with TYP_TKEYS added when the new row's standing changes what the key row shows, which the
; key asks eg_row for and frame byte 11 records. A move that scrolls by 1 to 5 rows stores TYP_TSCROLL + the rows, with 8 added when the
; first row shown moved up so the rows move down, and TRV_OLD the old cursor's row of the new window, FFh when it left. A
; move by a whole window or more stores 0, so the draw is the key's frame of the new window (try_tree_draw). A move that
; changes nothing, or no rows, stays. Out: A = SCR_REDRAW or SCR_STAY. Destroys every register but IY.
;
; The partial draws (try_tree_patch, from try_part). TYP_TMOVE + row: the old and the new cursor's rows are inverted in place,
; a row whose formula is still blank inverting as a blank row. TYP_TSCROLL + n: the rows of the window move by n rows at once
; (ui_shift_rows), the old cursor's row is inverted back, the rows that came in are drawn without a formula (indent, mark,
; the cursor's inverted), frame byte 10 follows the shift with the new rows' bits set, and the title is drawn again with the busy
; mark. A formula already drawn stays; the rows that came in take the idle calls (ty_tree). Both end by the Go key: frame byte
; 11 is 1 when the key row shows Go, and the key row is drawn again only when the cursor's row changes that: a move inside the
; window with TYP_TKEYS, a scroll when the cursor's row, which it draws, is open and byte 11 says not or the other way. In: A = scr_patch, TY_FRAME. Out: nothing. Destroys every register but IY. Interrupts and ports as the
; caller had them.
;
; Stack, the stub's return address counted, interrupts off: the key 28 bytes on the stub OS and 42 on the reference OS, a move inside
; the window 20 and 20, a scroll 32 and 46. The key and the scroll are deepest in the OS's lookup under ts_find, a move in the canvas.

TYP_TMOVE	.equ $40
TYP_TKEYS	.equ 8
TYP_TSCROLL	.equ $50
TRV_OLD		.equ TY_TP

tyk_tree_arrow:
	push bc
	call ts_find
	jr nc, tta_found
	pop bc
	jp tyk_stay
tta_found:
	ld (TY_BASE), hl
	call tyf_eg_counts
	pop hl
	or a
	jp nz, tyk_stay
	ld a, b
	or a
	jp z, tyk_stay
	ld ix, (TY_FRAME)
	ld d, (ix + TYF_TTOP)
	ld e, (ix + TYF_TAT)
	push de
	ld de, TYF_TAT
	add ix, de
	ld e, TRV_ROWS
	call tya_go
	pop de
	cp SCR_STAY
	ret z
	ld ix, (TY_FRAME)
	ld b, (ix + TYF_TTOP)
	ld a, b
	sub d
	jr z, tta_inside
	ld c, TYP_TSCROLL
	jr nc, tta_rows
	neg
	ld c, TYP_TSCROLL + 8
tta_rows:
	cp TRV_ROWS
	jr nc, tta_page
	add a, c
	ld c, a
	ld a, e
	sub b
	jr c, tta_gone
	cp TRV_ROWS
	jr c, tta_old
tta_gone:
	ld a, $FF
tta_old:
	ld (TRV_OLD), a
	ld a, c
	jr tta_patch
tta_inside:
	ld a, e
	sub d
	or TYP_TMOVE
	push af
tta_standing:
	ld a, (ix + TYF_TAT)
	call tyf_eg_row
tta_asked:
	or a
	jr nz, tta_kept
	ld a, c
	sub 1
	sbc a, a
	and 1
	ld ix, (TY_FRAME)
	cp (ix + TYF_SHOWN)
	jr z, tta_kept
	ld (ix + TYF_SHOWN), a
	pop af
	or TYP_TKEYS
	jr tta_patch
tta_kept:
	pop af
	jr tta_patch
tta_page:
	xor a
tta_patch:
	ld (scr_patch), a
	ld a, SCR_REDRAW
	ret

; In: A = scr_patch, TYP_TMOVE or more, TY_FRAME. A move inside the window or a scroll.
trv_arrow:
	cp TYP_TSCROLL
	jr nc, trv_scroll
	push af
	and 7
	inc a
	call tyf_ui_invert_row
	ld ix, (TY_FRAME)
	ld a, (ix + TYF_TAT)
	sub (ix + TYF_TTOP)
	inc a
	call tyf_ui_invert_row
	pop af
	bit 3, a
	ret z
	jp trv_key_row

; In: A = scr_patch, TYP_TSCROLL + 1 to 5, with 8 added for rows that move down. TRV_OLD, TY_FRAME.
trv_scroll:
	ld a, (TRV_OLD)
	push af
	ld a, (scr_patch)
	and 7
tsc_shift:
	push af
	ld a, (scr_patch)
	and 8
	ld c, a
	ld a, 1
	ld b, TRV_ROWS
	call tyf_ui_shift_rows
	pop af
	dec a
	jr nz, tsc_shift
	pop af
	cp TRV_ROWS
	jr nc, tsc_bits
	inc a
	call tyf_ui_invert_row
tsc_bits:
	ld ix, (TY_FRAME)
	ld a, (scr_patch)
	ld b, a
	and 7
	ld c, a
	ld e, a
	ld d, (ix + TYF_BITS)
	bit 3, b
	jr nz, tsc_down
tsc_up:
	srl d
	set 5, d
	dec e
	jr nz, tsc_up
	jr tsc_set
tsc_down:
	sla d
	set 0, d
	dec e
	jr nz, tsc_down
	ld a, d
	and $3F
	ld d, a
tsc_set:
	ld (ix + TYF_BITS), d
	xor a
	ld (TRV_GO), a
	bit 3, b
	jr nz, tsc_new
	ld a, TRV_ROWS
	sub c
tsc_new:
	push af
	push bc
	ld c, 0
	call trv_row
	pop bc
	pop af
	inc a
	dec c
	jr nz, tsc_new
	ld a, (TRV_GO)
	call trv_keys
	ld ix, (TY_FRAME)
	ld a, (ix + TYF_BITS)
	jp trv_title

; In: A = 1 when the cursor's row is open, else 0, TY_FRAME. Draws the key row again when that is not what frame byte 11 says it shows.
trv_keys:
	ld ix, (TY_FRAME)
	cp (ix + TYF_SHOWN)
	ret z
	ld (ix + TYF_SHOWN), a
trv_key_row:
	ld ix, (TY_FRAME)
	ld a, (ix + TYF_SHOWN)
	ld hl, STY_KEYS_NONE
	or a
	jr z, tvk_draw
	ld hl, STY_KEYS_GO
tvk_draw:
	push hl
	ld a, 7
	ld b, 1
	call tyf_ui_clear_rows
	ld hl, try_block
	ld de, TY_TEXT
	ld bc, TB_SIZE
	ldir
	pop hl
	jp tyf_ui_soft_keys

; In: A = the rows of the window still waiting for a formula, TY_FRAME. Draws the title as try_title_patch does, with the busy
; mark up when a row waits as well as when the scan's mark is.
trv_title:
	ld (TY_UNBOUND), a
	ld ix, (TY_FRAME)
	ld l, (ix + 2)
	ld h, (ix + 3)
	ld (TY_NUM), hl
	ld a, (ix + TYF_GOAL)
	ld (TY_GOAL), a
	ld a, (TY_UNBOUND)
	or a
	jr z, tvt_goal
	xor a
	ld (TY_GOAL), a
tvt_goal:
	ld hl, 0
	ld (APP_STAGE_TAG), hl
	ld (TY_NOPEN), hl
	call ts_find
	ret c
	ld (TY_BASE), hl
	call tyf_eg_counts
	ld a, d
	ld (TY_NOPEN), a
	ld a, (TY_UNBOUND)
	ld c, a
	call try_scan_up
	ld a, (TY_UNBOUND)
	or c
	ld (TY_UNBOUND), a
	jp try_title_row

; cu_prepare, which fm/fm.z80 includes just before fm/cursor.inc.

; Sets fv_cc when the cursor node is in the selected statement's table: fv_cf and fv_cl are then
; the first and last token of the node drawn in its place, the node itself or the outermost
; folded node it is hidden inside. A node whose first token has a width and is not an ellipsis is
; not hidden, since a fold gives every token it hides width 0; an unknown has bit 7 and is shown. Destroys all but IX and IY.
cu_prepare:
	call fo_table
	ret z
	ld a,(fv_curn)
	ld hl,fv_tcnt
	cp (hl)
	ret nc
	ld de,0
	call fo_row
	ld a,(hl)
	ld (fv_cf),a
	ld de,FM_PLANE
	add hl,de
	ld a,(hl)
	ld (fv_cl),a
	ld a,(fv_cf)
	ld l,a
	ld h,0
	add hl,hl
	add hl,hl
	ld de,(fv_tok)
	add hl,de
	inc hl
	ld a,(hl)
	or a
	jr z,cp_hidden
	inc hl
	inc hl
	bit FM_ELLIPSIS,(hl)
	jr z,cp_shown
	bit FM_UNKNOWN,(hl)
	jr nz,cp_shown
cp_hidden:
	ld a,(fv_curn)
	call fo_effective
	ld de,0
	call fo_row
	ld a,(hl)
	ld (fv_cf),a
	ld de,FM_PLANE
	add hl,de
	ld a,(hl)
	ld (fv_cl),a
cp_shown:
	ld a,(fv_x0)
	or a
	jr z,cp_x
	dec a
cp_x:
	ld (fv_x1),a
	ld a,1
	ld (fv_cc),a
	ret

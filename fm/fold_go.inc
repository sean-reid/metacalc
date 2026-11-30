; Sits in the padding of the tail of the one byte form block ui_tw4 (ui/jumpblocks.inc).

; The table is built here: A = 0, B = its node count.
fold_go:
	call fo_table
	ld a,(fv_fn)
	ld hl,fv_tcnt
	cp (hl)
	ld a,FM_ERR_INDEX
	jp nc,fm_fail
	ld a,(fv_fn)
	call fo_foldable
	ld b,0
	ld a,0
	jp z,fm_leave
	ld a,(fv_fn)
	ld de,3*FM_PLANE
	call fo_row
	ld a,(fv_fm)
	cp FM_MODE_TOGGLE
	ld c,a
	jr nz,fd_cmp
	ld a,(hl)
	xor 1
	ld c,a
fd_cmp:
	ld a,(hl)
	cp c
	ld a,0
	jp z,fm_leave
	ex de,hl
	call cl_flag
	ld a,FM_ERR_CLIPPED
	jp nz,fm_fail
	ld (hl),1
	ex de,hl
	ld (hl),c
	ld b,1
	xor a
	jp fm_leave

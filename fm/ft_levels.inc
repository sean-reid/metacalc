; Sits in the padding of the head of the two byte form block ui_tv3 (ui/jumpblocks.inc).

; Folds statements fv_f0 to fv_f1 - 1 level by level, deepest first, until their counted lines are
; at most fv_ftgt. out: NC when they fit, C when every level is folded and they do not.
ft_levels:
	call ft_fits
	ret nc
	call ft_deepest
fl_depth:
	ld a,(fv_f0)
	ld (fv_fs),a
fl_stmt:
	ld a,(fv_fs)
	call sel_index
	call ct_slot
	ld a,(hl)
	cp 2
	jr c,fl_next
	call ft_fold_depth
	or a
	jr z,fl_next
	call ft_dirty
	call ft_count
	call ft_fits
	ret nc
fl_next:
	ld hl,fv_fs
	inc (hl)
	ld a,(fv_f1)
	cp (hl)
	jr nz,fl_stmt
	ld a,(fv_fd)
	or a
	jr z,fl_none
	dec a
	ld (fv_fd),a
	jr fl_depth
fl_none:
	scf
	ret

; Sits in the padding of the head of the two byte form block ui_tv5 (ui/jumpblocks.inc).
; Holds ft_reset, ft_count and nb_exit.

; Selects statement fv_fs, clears its folds and its clip and counts its lines at its width. Destroys
; all but IX and IY.
ft_reset:
	ld a,(fv_fs)
	call sel_index
	call fo_table
	ld b,a
	ld hl,(fv_tb)
	ld de,3*FM_PLANE
	add hl,de
	ld c,0
rs_loop:
	ld a,(hl)
	or a
	jr z,rs_next
	ld (hl),0
	ld c,1
rs_next:
	inc hl
	djnz rs_loop
	ld a,c
	or a
	jr nz,rs_stale
	call cl_flag
	jr z,ft_count
rs_stale:
	call ft_dirty

; out: A = the lines statement fv_fs, selected, takes at its width. Destroys all but IX and IY.
ft_count:
	ld a,(fv_fs)
	ld hl,fv_last
	cp (hl)
	ld a,(fv_fhw)
	jr nz,fc_set
	ld a,(fv_fcw)
fc_set:
	ld (fv_limit),a
	jp fm_count

nb_exit:
	ld hl,(fv_then)
	jp (hl)

; fm_fit: folds the statements of the loaded assertion until together they fit a number of lines,
; as the host model's fit and fit_one do (crates/mcui/src/fold.rs). Its helpers ft_deepest,
; ft_fold_depth, ft_levels, ft_sum, ft_fits, ft_reset and ft_count sit in the canvas's padding
; (fm/ft_deepest.inc, fm/ft_fold_depth.inc, fm/ft_levels.inc, fm/ft_sum.inc, fm/ft_fits.inc and
; fm/ft_reset.inc), and ft_dirty is in fm/fo_effective.inc.
;
; The statements are numbered as the store holds them, the conclusion last. Each is selected in turn
; and its lines counted with fm_count, which keeps the count, so a fold changes the count of the one
; statement it touched and the total is a sum of bytes. fv_f0 to fv_f1 - 1 are the statements a pass
; works on, fv_ftgt the lines they must fit and fv_fs the one it is at.

; in: B = the lines to fit, D = the width of a hypothesis, E = the width of the conclusion
fit_each_body:
	call fm_need
	jp nz,fm_fail
	ld a,1
	jr ft_start

fit_body:
	call fm_need
	jp nz,fm_fail
	xor a
ft_start:
	ld (fv_fall),a
	ld a,$FF
	ld (fv_curn),a
	ld a,b
	ld (fv_frows),a
	ld a,d
	ld (fv_fhw),a
	ld a,e
	ld (fv_fcw),a
	call fm_same_library
	jp nz,fm_fail
	ld a,(fv_last)
	inc a
	ld a,FM_ERR_INDEX
	jp z,fm_fail
	xor a
	ld (fv_fs),a
ft_build:
	ld a,(fv_fs)
	call sel_index
	ld hl,ft_built
	ld (fv_then),hl
	jp nodes_have
ft_built:
	ld hl,fv_fs
	inc (hl)
	ld a,(fv_nw)
	cp (hl)
	jr nz,ft_build
	xor a
	ld (fv_fs),a
ft_init:
	call ft_reset
	ld hl,fv_fs
	inc (hl)
	ld a,(fv_nw)
	cp (hl)
	jr nz,ft_init
	ld (fv_f1),a
	xor a
	ld (fv_f0),a
	ld a,(fv_frows)
	ld (fv_ftgt),a
	ld hl,fv_fall
	bit 0,(hl)
	jr nz,ft_alone
	ld hl,fv_nw
	cp (hl)
	jr c,ft_alone
	call ft_levels
	jr ft_done
ft_alone:
	xor a
	ld (fv_fo),a
ft_one:
	ld a,(fv_fo)
	ld (fv_fs),a
	call ft_reset
	ld a,(fv_fo)
	ld (fv_f0),a
	inc a
	ld (fv_f1),a
	ld a,1
	ld (fv_ftgt),a
	call ft_levels
	ld hl,fv_fo
	inc (hl)
	ld a,(fv_nw)
	cp (hl)
	jr nz,ft_one
	ld a,(fv_last)
	ld (fv_fs),a
	ld (fv_f0),a
	inc a
	ld (fv_f1),a
	call ft_reset
	ld a,(fv_frows)
	ld (fv_ftgt),a
	call ft_levels
	jr nc,ft_done
	ld a,(fv_last)
	ld (fv_fs),a
	call ft_reset
	ld a,1
	ld (fv_ftgt),a
	call ft_levels
ft_done:
	xor a
	ld (fv_f0),a
	ld a,(fv_nw)
	ld (fv_f1),a
	call ft_sum
	push hl
	ld a,(fv_last)
	call sel_index
	pop hl
	xor a
	ld b,a
	jp fm_leave

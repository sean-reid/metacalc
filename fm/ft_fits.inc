; Sits in the padding of the tail of the ui_tblk page (ui/tables.inc).

; out: C when the counted lines of statements fv_f0 to fv_f1 - 1 are more than fv_ftgt. Destroys AF
; BC DE HL.
ft_fits:
	call ft_sum
	ld a,h
	or a
	scf
	ret nz
	ld a,(fv_ftgt)
	cp l
	ret

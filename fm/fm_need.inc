; Sits in the padding of the empty block ui_hole (ui/jumpblocks.inc).

; out: Z when fm is open, else NZ and A = FM_ERR_NOT_OPEN. Keeps BC, DE and HL.
fm_need:
	ld a,(fv_open)
	cp FM_OPEN_MAGIC & $FF
	jr nz,fn_closed
	ld a,(fv_open+1)
	cp FM_OPEN_MAGIC >> 8
	ret z
fn_closed:
	ld a,FM_ERR_NOT_OPEN
	or a
	ret

; Sits in the padding of the tail of the two byte form block ui_tv1 (ui/jumpblocks.inc).

; in: fv_limit = the width. out: A = the lines the selected statement takes at that width with its
; folds applied. The count is kept in fv_rows with its width in fv_rwid, one byte for each loaded
; statement, and bit 1 of the header's last byte says it is current: a call with the same width
; reads it back, and fm_rows reads it too. A load starts the byte at 0, and fm_fold and the pass
; that applies folds clear the bit. Destroys all but IX and IY.
fm_count:
	call fm_cached
	ret c
	call fo_fresh
	xor a
	ld (fv_draw),a
	call fm_lay
	call ct_slot
	ld a,(fv_line)
	ld (hl),a
	ld de,FM_MAX_STMTS
	add hl,de
	ld a,(fv_limit)
	ld (hl),a
	call fm_hdr7
	set FM_COUNTED,(hl)
	ld a,(fv_line)
	ret

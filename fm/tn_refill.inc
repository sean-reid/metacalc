; Sits in the padding of the tail of the one byte form block ui_tw2 (ui/jumpblocks.inc).

; Reads the next 255 bytes of the tree, or what is left of it, into FM_SCRATCH.
tn_refill:
	ld hl,(fv_tl)
	ld de,(fv_tleft)
	or a
	sbc hl,de
	ld de,(fv_ts)
	add hl,de
	ld a,(fv_ts+2)
	adc a,0
	ld (fv_src),hl
	ld (fv_src+2),a
	ld bc,(fv_tleft)
	ld a,b
	or a
	jr z,tr_held
	ld bc,255
tr_held:
	ld a,c
	ld (fv_tc),a
	ld hl,FM_SCRATCH
	ld (fv_tp),hl
	ld de,FM_SCRATCH
	ld hl,(fv_src)
	ld a,(fv_src+2)
	inc a
	jr nz,tr_flash
	ldir
	xor a
	ret
tr_flash:
	dec a
	call lib_read
	ret z
	call fm_reader_status
	or a
	ret

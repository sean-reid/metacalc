; Sits in the padding of the head of the two byte form block ui_tv6 (ui/jumpblocks.inc).
; Holds clip_body and fo_row.

; in: B = the lines to keep, D = the width in pixels
clip_body:
	call fm_need
	jp nz,fm_fail
	ld a,b
	ld (fv_kr),a
	ld a,d
	ld (fv_limit),a
	ld a,(fv_count)
	or a
	ld a,FM_ERR_INDEX
	jp z,fm_fail
	call cl_flag
	ld a,FM_ERR_CLIPPED
	jp nz,fm_fail
	call fm_count
	ld b,a
	ld a,(fv_kr)
	cp b
	jr nc,cb_fits
	ld a,$FF
	ld (fv_curn),a
	call clip_scan
	call clip_apply
	ld a,(fv_kn)
	ld b,a
cb_fits:
	xor a
	jp fm_leave

; in: A = a node. out: HL = its row in the plane at offset DE from FM_FIRST. Destroys DE.
fo_row:
	ld hl,(fv_tb)
	add hl,de
	ld e,a
	ld d,0
	add hl,de
	ret

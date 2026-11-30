; Sits in the padding of the tail of the one byte form block ui_tw7 (ui/jumpblocks.inc).
; Holds cursor_body and lt_measure.

; in: E = a node, FFh for none. Stores it when the table is built and has the node.
cursor_body:
	call fm_need
	jp nz,fm_fail
	ld a,e
	inc a
	jr z,cb_store
	ld hl,(fv_hdr)
	ld a,l
	add a,3
	ld l,a
	ld a,e
	cp (hl)
	jr nc,cb_index
	ld a,l
	add a,4
	ld l,a
	bit FM_CLIPPED,(hl)
	jr nz,cb_clipped
cb_store:
	ld a,e
	ld (fv_curn),a
	xor a
	ld b,a
	jp fm_leave
cb_index:
	ld a,FM_ERR_INDEX
	jp fm_fail
cb_clipped:
	ld a,FM_ERR_CLIPPED
	jp fm_fail

; Measures symbol fv_id once for the library: its token's width and spacing flags go to FM_SYMW and
; FM_SYMF, the flags with bit 7 set. out: Z, or NZ with A = FM_ERR_BAD for a token wider than 255
; pixels. Destroys all but IX and IY.
lt_measure:
	ld a,(fv_id)
	call fm_codes
	push hl
	dec hl
	dec hl
	ld a,(hl)
	ld (fv_tmp),a
	pop hl
	call ui_text_width
	ex de,hl
	call fm_restore
	ld a,d
	or a
	jr nz,lt_unfit
	ld a,(fv_id)
	ld l,a
	ld h,FM_SYMW>>8
	ld (hl),e
	inc h
	ld a,(fv_tmp)
	or $80
	ld (hl),a
	xor a
	ret
lt_unfit:
	ld a,FM_ERR_BAD
	or a
	ret

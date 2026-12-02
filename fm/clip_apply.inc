; clip_apply, which fm/fm.z80 includes in the normal flow before fm/clip.inc.

; Rewrites the records from the cut on and sets the header: the line count kept for the width, the
; counted bit and the clipped bit. With fv_unk set the flags of the ellipsis and of the hidden records are
; cu_unk's (fm/unk_apply.inc). Destroys all but IX and IY.
clip_apply:
	ld a,(fv_kp)
	ld d,a
	ld c,FM_PAD_VAR
	call fm_gap
	ld hl,(fv_kb)
	inc hl
	ld a,(fv_ew)
	ld (hl),a
	inc hl
	ld (hl),e
	inc hl
	ld a,(fv_unk)
	or a
	jp nz,cu_unk
	ld (hl),FM_PAD_VAR | (1<<FM_ELLIPSIS)
	inc hl
	push hl
	ld a,(fv_count)
	ld l,a
	ld h,0
	add hl,hl
	add hl,hl
	ld de,(fv_tok)
	add hl,de
	ex de,hl
	pop hl
ca_hide:
	ld a,l
	cp e
	jr nz,ca_one
	ld a,h
	cp d
	jr z,ca_done
ca_one:
	ld c,(hl)
	ld b,FM_SYMF>>8
	ld a,(bc)
	and $0F
	inc hl
	ld (hl),0
	inc hl
	ld (hl),0
	inc hl
	ld (hl),a
	inc hl
	jr ca_hide
ca_done:
	call ct_slot
	ld a,(fv_kn)
	ld (hl),a
	ld de,FM_MAX_STMTS
	add hl,de
	ld a,(fv_limit)
	ld (hl),a
	call fm_hdr7
	set FM_COUNTED,(hl)
	set FM_CLIPPED,(hl)
	ret

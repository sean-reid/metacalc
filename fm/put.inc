; fm_put.

; in: B = the token count, the tokens in FM_SCRATCH, HL = the tree's length, the tree at fv_tre, and
; after it one byte for each token FFh. IX is the first of those bytes while the tokens load.
put_body:
	call fm_need
	jp nz,fm_fail
	ld a,(fv_gen)
	inc a
	ld (fv_gen),a
	push hl
	ld de,(fv_tre)
	add hl,de
	jr c,pu_room
	ld de,FM_TREES+FM_TREES_SIZE-1
	or a
	sbc hl,de
	jr c,pu_fits
pu_room:
	pop hl
	ld a,FM_ERR_LIMIT
	jp fm_fail
pu_fits:
	pop hl
	push hl
	ld de,(fv_tre)
	add hl,de
	inc hl
	inc hl
	push hl
	pop ix
	ld hl,(fv_ntok)
	ld de,(fv_tokp)
	push hl
	push de
	ld c,FM_PUT_TREE
	call ld_statement
	jr z,pu_stored
	pop de
	pop hl
	ld (fv_tokp),de
	ld (fv_ntok),hl
	pop hl
	jp fm_fail
pu_stored:
	pop de
	pop hl
	pop de
	ld hl,(fv_tre)
	push hl
	inc hl
	inc hl
	add hl,de
	ld (fv_tre),hl
	push ix
	pop bc
	xor a
	sbc hl,bc
	pop hl
	ld (hl),e
	inc hl
	jr z,pu_plain
	set 7,d
	ld a,d
	ld (fv_unk),a
pu_plain:
	ld (hl),d
	ld a,(fv_nw)
	ld b,a
	dec a
	ld (fv_nhyps),a
	jr nz,pu_done
	ld (fv_last),a
pu_done:
	xor a
	jp fm_leave

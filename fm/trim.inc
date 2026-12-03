; fm_trim and the tree store lookup nodes uses.

; in: E = a statement's index.
trim_body:
	call fm_need
	jp nz,fm_fail
	ld a,(FM_HDR+6)
	cp FM_PUT_TREE
	jr nz,tm_index
	ld a,e
	ld hl,fv_nw
	cp (hl)
	jr nc,tm_index
	or a
	jr nz,tm_cut
	call fm_clear
	jr tm_done
tm_cut:
	ld hl,fv_gen
	inc (hl)
	ld (fv_k),a
	call fm_tree_at
	ld (fv_tre),hl
	ld a,(fv_nw)
	ld hl,fv_k
	sub (hl)
	ld b,a
	ld a,(hl)
	add a,a
	add a,a
	add a,a
	ld l,a
	ld h,FM_HDR>>8
	ld e,(hl)
	inc hl
	ld d,(hl)
	ld (fv_tokp),de
	push hl
	ex de,hl
	ld de,FM_TOKENS
	or a
	sbc hl,de
	srl h
	rr l
	srl h
	rr l
	ld (fv_ntok),hl
	pop hl
	inc hl
	inc hl
tm_rows:
	ld a,(hl)
	or a
	jr nz,tm_found
	ld de,8
	add hl,de
	djnz tm_rows
	jr tm_top
tm_found:
	inc hl
	ld e,(hl)
	inc hl
	ld d,(hl)
	ld (fv_nused),de
tm_top:
	ld a,(fv_k)
	ld (fv_nw),a
	dec a
	ld (fv_nhyps),a
	ld a,$FF
	ld (fv_curn),a
	xor a
	call sel_index
tm_done:
	ld a,(fv_nw)
	ld b,a
	xor a
	jp fm_leave
tm_index:
	ld hl,fv_gen
	inc (hl)
	ld a,FM_ERR_INDEX
	jp fm_fail

; in: A = a statement's index. out: HL = the address in the tree store where the trees of the
; statements before it end. Destroys AF BC DE.
fm_tree_at:
	ld hl,FM_TREES
	or a
	ret z
	ld b,a
	ld de,FM_HDR+6
ta_loop:
	ld a,(de)
	cp FM_PUT_TREE
	jr nz,ta_next
	push de
	ld e,(hl)
	inc hl
	ld d,(hl)
	res 7,d
	inc hl
	add hl,de
	pop de
ta_next:
	ld a,e
	add a,8
	ld e,a
	djnz ta_loop
	ret

; Parse trees and the syntax table. See lib.z80 for the contract.

lib_syntax_count:
	call lr_need
	ret nz
	ld a,(ls_have)
	and LS_TREES
	jp z,lsx_nothing
	ld hl,(ls_tr_n)
	xor a
	ret

lib_syntax:
	ld (lr_cn),hl
	call lr_need
	ret nz
	ld a,(ls_have)
	and LS_TREES
	jp z,lsx_nothing
	ld hl,(lr_cn)
	ld de,(ls_tr_n)
	or a
	sbc hl,de
	jp nc,lr_bad_index
	ld hl,(lr_cn)
	ld d,h
	ld e,l
	add hl,hl
	add hl,de
	ld bc,2
	add hl,bc
	xor a
	ld de,ls_tr
	call lsx_add3
	ld de,lr_hdr
	ld bc,3
	call lr_rd
	ret nz
	ld hl,(lr_hdr)
	ld de,(lr_count)
	or a
	sbc hl,de
	jp nc,lr_bad
	ld a,(lr_hdr+2)
	ld b,a
	ld hl,(lr_hdr)
	xor a
	ret

lib_arities:
	ld (lr_bufp),de
	ld (lr_cn),bc
	call lr_need
	jr nz,la_refused
	ld a,(ls_have)
	and LS_TREES
	jr nz,la_have
	call lsx_nothing
	jr la_refused
la_have:
	ld hl,(ls_tr_n)
	ld de,(lr_cn)
	ex de,hl
	or a
	sbc hl,de
	jr c,la_arg
	ex de,hl
	ld a,h
	or l
	jr z,la_walk
	ld b,h
	ld c,l
	ld de,(lr_bufp)
	add hl,de
	jr c,la_arg
	call lr_overlap
	jr nz,la_refused
	call lr_clear_of_bounce
	jr z,la_walk
la_refused:
	ld hl,0
	ret
la_arg:
	call lr_bad_arg
	jr la_refused
la_walk:
	ld hl,2
	xor a
	ld de,ls_tr
	call lsx_add3
	call lw_seek
	ld hl,(ls_tr_n)
	ld (lr_cn),hl
la_entry:
	ld hl,(lr_cn)
	ld a,h
	or l
	jr z,la_done
	ld a,3
	call lw_need
	jr nz,la_stop
	call lw_ptr
	ld e,(hl)
	inc hl
	ld d,(hl)
	inc hl
	ld b,(hl)
	ld hl,(lr_count)
	ex de,hl
	or a
	sbc hl,de
	jr nc,la_bad
	ld hl,(lr_bufp)
	ld (hl),b
	inc hl
	ld (lr_bufp),hl
	ld hl,(lr_cn)
	dec hl
	ld (lr_cn),hl
	ld bc,3
	call lw_skip
	jr la_entry
la_done:
	ld hl,(ls_tr_n)
	xor a
	ret
la_bad:
	call lr_bad
la_stop:
	push af
	ld hl,(ls_tr_n)
	ld de,(lr_cn)
	or a
	sbc hl,de
	pop af
	ret

lib_tree:
	ld (lr_bufp),de
	ld (lr_cn),hl
	ld a,b
	ld (lr_k),a
	call lr_need
	ret nz
	ld bc,255
	call lr_chkbuf
	ret nz
	ld a,(ls_have)
	and LS_TREES
	jp z,lsx_nothing
	ld hl,(lr_cn)
	ld de,(lr_count)
	or a
	sbc hl,de
	jp nc,lr_bad_index
	ld hl,(lr_cn)
	call lr_record
	ret nz
	call ltr_essentials
	ret nz
	ld a,(lr_k)
	cp $FF
	jr nz,ltr_known
	ld a,(lr_len)
	ld (lr_k),a
ltr_known:
	ld hl,lr_len
	cp (hl)
	jr z,ltr_in_range
	jp nc,lr_bad_index
ltr_in_range:
	ld hl,(ls_tr_n)
	ld d,h
	ld e,l
	add hl,hl
	add hl,de
	ld b,h
	ld c,l
	ld hl,(lr_cn)
	xor a
	add hl,hl
	rla
	add hl,hl
	rla
	call lr_adv
	ld bc,2
	call lr_adv
	ld de,ls_tr
	call lsx_add3
	jp c,lr_bad
	call lsx_entry4
	ret nz
	ld (lr_tr),hl
	ld (lr_tr+2),a
	ld bc,1
	ld de,ls_tr
	call lsx_within
	ret nz
	ld hl,(lr_tr)
	ld a,(lr_tr+2)
	call lw_seek
	ld a,(lr_len)
	ld (lr_id),a
	xor a
	ld (lr_want),a
ltr_all:
	call ltr_head
	ret nz
	ld a,(lr_want)
	ld hl,lr_k
	cp (hl)
	jr nz,ltr_next
	call lw_pos
	ld (lr_n),hl
	ld (lr_tc),a
	ld hl,(lr_hdr)
	ld (lr_sr),hl
	ld a,(lr_hdr+2)
	ld (lr_sid),a
ltr_next:
	ld bc,(lr_hdr)
	call lw_skip
	ld a,(lr_id)
	or a
	jr z,ltr_whole
	dec a
	ld (lr_id),a
	ld hl,lr_want
	inc (hl)
	jr ltr_all
ltr_whole:
	call lw_pos
	ld (ls_te),hl
	ld (ls_te+2),a
	ld hl,(lr_tr)
	ld a,(lr_tr+2)
	ld (ls_ts),hl
	ld (ls_ts+2),a
	call lsx_chunk
	ret nz
	ld hl,ls_tr
	call lsx_item_ends
	ret nz
	ld a,(lr_sid)
	or a
	jp nz,lsx_nothing
	ld hl,(lr_sr)
	ld a,h
	or l
	jp z,lr_bad
	ld hl,(lr_n)
	ld a,(lr_tc)
	ld (lr_tr),hl
	ld (lr_tr+2),a
	ld bc,(lr_sr)
	ld de,ls_tr
	call lsx_within
	ret nz
	ld bc,(lr_sr)
	ld a,b
	or a
	jr nz,ltr_cap
	ld a,c
	cp 255
	jr c,ltr_copy
ltr_cap:
	ld bc,255
ltr_copy:
	ld hl,(lr_tr)
	ld a,(lr_tr+2)
	ld de,(lr_bufp)
	call lr_rd
	ret nz
	ld bc,(lr_sr)
	ld hl,(lr_tr)
	ld a,(lr_tr+2)
	ld e,a
	ld d,0
	xor a
	ret

; The essential hypotheses of the described assertion.
; out: Z and lr_len = how many, or NZ and A = status. Destroys all but IX, IY.
ltr_essentials:
	ld hl,(lr_dhyps)
	ld a,(lr_dhyps+2)
	call lw_seek
	ld a,(lr_dnhyps)
	ld (lr_want),a
	xor a
	ld (lr_len),a
ltr_count:
	ld a,(lr_want)
	or a
	ret z
	call lhy_head
	ret nz
	push bc
	call lw_ptr
	ld a,(hl)
	ld hl,lr_len
	add a,(hl)
	ld (hl),a
	pop bc
	call lw_skip
	ld hl,lr_want
	dec (hl)
	jr ltr_count

; The header of the tree at the window's cursor, which moves to the tree's first byte.
; out: Z, lr_hdr = the length (2), lr_hdr+2 = 1 for no tree else 0; or NZ and A = status.
; Destroys all but IX, IY.
ltr_head:
	ld a,3
	call lw_need
	ret nz
	call lw_ptr
	ld a,(hl)
	ld bc,1
	cp $FE
	jr z,ltr_empty
	cp $FF
	jr z,ltr_long
	ld (lr_hdr),a
	xor a
	ld (lr_hdr+1),a
	ld (lr_hdr+2),a
	jr ltr_header
ltr_long:
	inc hl
	ld a,(hl)
	ld (lr_hdr),a
	inc hl
	ld a,(hl)
	ld (lr_hdr+1),a
	xor a
	ld (lr_hdr+2),a
	ld bc,3
	jr ltr_header
ltr_empty:
	xor a
	ld (lr_hdr),a
	ld (lr_hdr+1),a
	inc a
	ld (lr_hdr+2),a
ltr_header:
	call lw_skip
	xor a
	ret

lib_sections:
	call lr_need
	ret nz
	ld a,(ls_have)
	and LS_TITLES|LS_GLYPHS|LS_TREES|LS_SHAPES|LS_KINDS|LS_ORDER|LS_CAND
	ld b,a
	xor a
	ret

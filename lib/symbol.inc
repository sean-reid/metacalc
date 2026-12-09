; Symbol names from the index lib_open built.

lib_symbol_name:
	ld (lr_bufp),de
	ld (lr_id),a
	call lr_need
	ret nz
	ld bc,255
	call lr_chkbuf
	ret nz
	ld a,(lr_nsyms)
	ld hl,lr_id
	cp (hl)
	jr z,lr_bad_index
	jr c,lr_bad_index
	ld a,(hl)
	ld l,a
	ld h,0
	add hl,hl
	ld de,LIB_INDEX
	add hl,de
	ld e,(hl)
	inc hl
	ld d,(hl)
	inc hl
	ld c,(hl)
	inc hl
	ld b,(hl)
	ld h,b
	ld l,c
	or a
	sbc hl,de
	dec hl
	dec hl
	ld a,l
	ld (lr_len),a
	ex de,hl
	ld de,20
	add hl,de
	ld a,0
	adc a,0
	ld (lr_ent),hl
	ld (lr_ent+2),a
	ld a,(lr_id)
	ld hl,lr_consts
	cp (hl)
	ld a,$FF
	jr c,lsn_typecode
	ld hl,(lr_ent)
	ld a,(lr_ent+2)
	ld de,lr_tc
	ld bc,1
	call lr_rd
	ret nz
	ld a,(lr_tc)
lsn_typecode:
	ld (lr_tc),a
	ld a,(lr_len)
	or a
	jr z,lsn_done
	ld c,a
	ld b,0
	ld hl,(lr_ent)
	ld a,(lr_ent+2)
	ld de,2
	add hl,de
	adc a,0
	ld de,(lr_bufp)
	call lr_rd
	ret nz
lsn_done:
	ld a,(lr_len)
	ld b,a
	ld a,(lr_tc)
	ld c,a
	xor a
	ret

#ifndef LIB_NO_TYPECODES
; The typecode of each variable in index order, one byte each, written to the caller's buffer.
lib_typecodes:
	ld (lr_bufp),de
	ld (lr_cn),bc
	call lr_need
	ret nz
	ld a,(lr_nsyms)
	ld hl,lr_consts
	sub (hl)
	ld b,a
	ret z
	ld e,a
	ld d,0
	ld hl,(lr_cn)
	or a
	sbc hl,de
	jr c,ltc_arg
	ld hl,(lr_bufp)
	add hl,de
	jr c,ltc_arg
	ld b,d
	ld c,e
	ld de,(lr_bufp)
	call lr_overlap
	ret nz
	call lr_clear_of_bounce
	ret nz
	ld a,(lr_consts)
	ld (lr_k),a
	call ltc_entry
	call lw_seek
ltc_loop:
	ld a,1
	call lw_need
	ret nz
	call lw_ptr
	ld a,(hl)
	ld hl,(lr_bufp)
	ld (hl),a
	inc hl
	ld (lr_bufp),hl
	ld a,(lr_k)
	inc a
	ld (lr_k),a
	ld hl,lr_nsyms
	cp (hl)
	jr z,ltc_done
	call ltc_index
	push hl
	ld a,(lr_k)
	dec a
	call ltc_index
	pop de
	ex de,hl
	or a
	sbc hl,de
	ld b,h
	ld c,l
	call lw_skip
	jr ltc_loop
ltc_done:
	ld a,(lr_nsyms)
	ld hl,lr_consts
	sub (hl)
	ld b,a
	xor a
	ret
ltc_arg:
	jp lr_bad_arg

; in: A = a symbol id. out: HL = its entry's offset in the symbol table. Destroys DE.
ltc_index:
	ld l,a
	ld h,0
	add hl,hl
	ld de,LIB_INDEX
	add hl,de
	ld e,(hl)
	inc hl
	ld d,(hl)
	ex de,hl
	ret

; in: lr_k = a symbol id. out: A:HL = its entry's offset in the library. Destroys DE.
ltc_entry:
	ld a,(lr_k)
	call ltc_index
	ld de,20
	add hl,de
	ld a,0
	adc a,0
	ret
#endif

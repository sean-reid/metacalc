; Reader glue: the 24 bit offset in V_TOFF, a tree's header and body.

; V_TOFF += BC. Destroys A, HL.
eg_toff_add:
	ld l,(ix+V_TOFF)
	ld h,(ix+V_TOFF+1)
	add hl,bc
	ld (ix+V_TOFF),l
	ld (ix+V_TOFF+1),h
	ld a,(ix+V_TOFF+2)
	adc a,0
	ld (ix+V_TOFF+2),a
	ret

; out: A:HL = V_TOFF.
eg_toff_get:
	ld l,(ix+V_TOFF)
	ld h,(ix+V_TOFF+1)
	ld a,(ix+V_TOFF+2)
	ret

; in: HL = assertion number, V_NSYN. out: Z and V_TOFF = the offset of its first tree, or NZ and
; A = status. The row is the 4 bytes at trees offset + 2 + 3 * syntax axioms + 4 * number.
eg_item_row:
	xor a
	add hl,hl
	rla
	add hl,hl
	rla
	ld (ix+V_TOFF),l
	ld (ix+V_TOFF+1),h
	ld (ix+V_TOFF+2),a
	ld l,(ix+V_NSYN)
	ld h,0
	ld c,l
	ld b,h
	add hl,hl
	add hl,bc
	inc hl
	inc hl
	ld b,h
	ld c,l
	call eg_toff_add
	ld bc,(ls_tr)
	call eg_toff_add
	ld a,(ls_tr+2)
	add a,(ix+V_TOFF+2)
	ld (ix+V_TOFF+2),a
	call eg_toff_get
	ld bc,4
	ld de,EG_ITEM
	EG_CALL(eg_lib_read)
	ret nz
	ld a,(EG_ITEM+3)
	or a
	jr nz,ei_bad
	ld hl,(EG_ITEM)
	ld a,(EG_ITEM+2)
	ld (ix+V_TOFF),l
	ld (ix+V_TOFF+1),h
	ld (ix+V_TOFF+2),a
	xor a
	ret
ei_bad:
	ld a,EG_LIBRARY
	or a
	ret

; in: V_TOFF = a tree's header. out: Z, V_TLEN = its length (1 to EG_ITEM_SIZE), V_TOFF = its
; body; or NZ and A = status. A tree stored as none is EG_NOT_ASSERTION; a length coded in three
; bytes that fits one, or no length, or more than the buffer holds is EG_LIBRARY.
eg_head:
	call eg_toff_get
	ld bc,1
	ld de,EG_ITEM
	EG_CALL(eg_lib_read)
	ret nz
	ld a,(EG_ITEM)
	cp $FE
	jr z,eh_none
	cp $FF
	jr z,eh_long
	ld (ix+V_TLEN),a
	ld (ix+V_TLEN+1),0
	ld bc,1
	jr eh_set
eh_long:
	ld bc,1
	call eg_toff_add
	call eg_toff_get
	ld bc,2
	ld de,EG_ITEM
	EG_CALL(eg_lib_read)
	ret nz
	ld hl,(EG_ITEM)
	ld a,h
	or a
	jr nz,eh_big
	ld a,l
	cp $FE
	jr c,eh_big
	ld (ix+V_TLEN),l
	ld (ix+V_TLEN+1),h
	ld bc,2
eh_set:
	call eg_toff_add
	ld a,(ix+V_TLEN+1)
	or a
	jr nz,eh_big
	ld a,(ix+V_TLEN)
	or a
	jr z,eh_big
	cp EG_ITEM_SIZE + 1
	jr nc,eh_big
	xor a
	ret
eh_big:
	ld a,EG_LIBRARY
	or a
	ret
eh_none:
	ld a,EG_NOT_ASSERTION
	or a
	ret

; in: V_TOFF = a tree's body, V_TLEN. out: Z, the body in EG_ITEM and V_TOFF at the next header;
; or NZ and A = status.
eg_body:
	ld c,(ix+V_TLEN)
	ld b,(ix+V_TLEN+1)
	push bc
	call eg_toff_get
	ld de,EG_ITEM
	EG_CALL(eg_lib_read)
	pop bc
	ret nz
	call eg_toff_add
	xor a
	ret

; After lib_record. out: A = the first symbol of the conclusion, the typecode, Z; or NZ and the
; reader's status; a conclusion of no symbols jumps to `bad`. Destroys all but IX.
#macro EG_TYPECODE(bad)
	ld a,(lr_dclen)
	or a
	jp z,bad
	ld hl,(lr_dconc)
	ld a,(lr_dconc+2)
	ld bc,1
	ld de,EG_ITEM
	EG_CALL(eg_lib_read)
	ret nz
	ld a,(EG_ITEM)
#endmacro

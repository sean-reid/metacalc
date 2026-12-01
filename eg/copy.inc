; Scanning a tree of the library and copying it to the heap.

; in: HL = a tree in EG_ITEM, BC = its length. Checks the tree is whole, no node and no variable
; is past what the library has (syntax index under V_NSYN, no escape bytes), adds its bytes to
; V_BYTES and its variable occurrences to V_OCC, and sets each variable in EG_VSET, counting the
; new ones in V_DCOUNT. out: Z, or NZ and A = EG_LIBRARY. Destroys all but IX.
eg_scan:
	ld (ix+V_NEED),1
	push hl
	push bc
	EG_PTR(EG_ARITY)
	ex de,hl
	pop bc
	pop hl
es_loop:
	ld a,(ix+V_NEED)
	or a
	jr z,es_bad
	ld a,(hl)
	inc hl
	cp $80
	jr nc,es_var
	cp (ix+V_NSYN)
	jr nc,es_bad
	push hl
	ld l,a
	ld h,0
	add hl,de
	ld a,(hl)
	pop hl
	add a,(ix+V_NEED)
	jr c,es_bad
	dec a
	ld (ix+V_NEED),a
	jr es_next
es_var:
	cp $FF
	jr z,es_bad
	sub $80
	call eg_mark
	inc (ix+V_OCC)
	jr nz,es_occ
	inc (ix+V_OCC+1)
es_occ:
	dec (ix+V_NEED)
es_next:
	dec bc
	ld a,b
	or c
	jr nz,es_loop
	ld a,(ix+V_NEED)
	or a
	jr nz,es_bad
	ret
es_bad:
	ld a,EG_LIBRARY
	or a
	ret

; in: A = a variable index, 0 to 126. out: HL = the byte of EG_VSET that holds its bit, A = the
; bit's mask. Destroys B, C, D, E.
#macro EG_VBIT()
	ld c,a
	and 7
	ld e,a
	ld d,0
	ld hl,eg_bits
	add hl,de
	ld b,(hl)
	EG_PTR(EG_VSET)
	ld a,c
	rrca
	rrca
	rrca
	and $1F
	ld e,a
	ld d,0
	add hl,de
	ld a,b
#endmacro

eg_bits:
	.db 1, 2, 4, 8, 16, 32, 64, 128

; in: A = a variable index, 0 to 126. Sets its bit in EG_VSET, counting it in V_DCOUNT when it was
; clear. Keeps BC, DE, HL.
eg_mark:
	push bc
	push de
	push hl
	EG_VBIT()
	ld b,a
	and (hl)
	jr nz,em_done
	ld a,b
	or (hl)
	ld (hl),a
	inc (ix+V_DCOUNT)
em_done:
	pop hl
	pop de
	pop bc
	ret

; Gives each variable in EG_VSET its rank among them, rising with the index, in EG_RANK, and makes
; an unknown for it: id V_NUNK + rank, unbound, holding the variable's index. V_BASE_ID is
; set to the first id and V_NUNK counts them. The caps are checked before this. Destroys all but
; IX.
eg_ranks:
	ld a,(ix+V_NUNK)
	ld (ix+V_BASE_ID),a
	EG_PTR(EG_UNK)
	ld e,a
	ld d,0
	push hl
	ld h,d
	ld l,e
	add hl,hl
	add hl,de
	pop de
	add hl,de
	ld (ix+V_RETURN),l
	ld (ix+V_RETURN+1),h
	EG_PTR(EG_VSET)
	push hl
	EG_PTR(EG_RANK)
	ex de,hl
	pop hl
	ld (ix+V_TMP),16
	ld (ix+V_TMP+1),0
	ld (ix+V_TMP+2),0
er_byte:
	ld a,(hl)
	inc hl
	or a
	jr nz,er_bits
	ld bc,8
	ex de,hl
	add hl,bc
	ex de,hl
	ld a,(ix+V_TMP+2)
	add a,8
	ld (ix+V_TMP+2),a
	jr er_next
er_bits:
	ld b,a
	ld c,8
er_bit:
	srl b
	jr nc,er_no
	ld a,(ix+V_TMP+1)
	ld (de),a
	inc (ix+V_TMP+1)
	push hl
	ld l,(ix+V_RETURN)
	ld h,(ix+V_RETURN+1)
	xor a
	ld (hl),a
	inc hl
	ld (hl),a
	inc hl
	ld a,(ix+V_TMP+2)
	ld (hl),a
	inc hl
	ld (ix+V_RETURN),l
	ld (ix+V_RETURN+1),h
	pop hl
er_no:
	inc de
	inc (ix+V_TMP+2)
	dec c
	jr nz,er_bit
er_next:
	dec (ix+V_TMP)
	jr nz,er_byte
	ld a,(ix+V_NUNK)
	add a,(ix+V_DCOUNT)
	ld (ix+V_NUNK),a
	ret

; in: HL = a tree in EG_ITEM, BC = its length, DE = the destination in the heap, V_MODE bit 0
; (0 copies the bytes, 1 makes each variable the unknown leaf FFh, V_BASE_ID + rank). out: DE =
; the end of the copy. The tree was checked by eg_scan, and the destination has room because the
; heap cap was checked from the counts that scan made. Destroys all but IX.
eg_copy:
	ld a,l
	add a,c
	ld (ix+V_TMP),a
	push hl
	push de
	EG_PTR(EG_RANK)
	ld b,h
	ld c,l
	pop de
	pop hl
ec_loop:
	ld a,(hl)
	inc hl
	cp $80
	jr c,ec_put
	bit 0,(ix+V_MODE)
	jr z,ec_put
	sub $80
	push hl
	ld l,a
	ld h,0
	add hl,bc
	ld a,(hl)
	pop hl
	add a,(ix+V_BASE_ID)
	ld (ix+V_TMP+1),a
	ld a,$FF
	ld (de),a
	inc de
	ld a,(ix+V_TMP+1)
ec_put:
	ld (de),a
	inc de
	ld a,l
	cp (ix+V_TMP)
	jr nz,ec_loop
	ret

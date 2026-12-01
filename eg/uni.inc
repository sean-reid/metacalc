; The lockstep scan of two terms: unification, or with V_MODE bit 1 set equality.

; in: HL = the first term, DE = the second, V_MODE bit 1 set for equality. out: A = 0 (unified,
; or equal), EG_CONSTRUCTOR (the terms differ), EG_OCCURS, EG_TOO_LARGE. A unified pair has
; bound unknowns; the caller rolls back after a failure. Destroys all but IX.
eg_uni:
	ld (ix+V_PA),l
	ld (ix+V_PA+1),h
	ld (ix+V_PB),e
	ld (ix+V_PB+1),d
	ld hl,1
	ld (ix+V_PA+2),l
	ld (ix+V_PA+3),h
	ld (ix+V_PB+2),l
	ld (ix+V_PB+3),h
	xor a
	ld (ix+V_PA+4),a
	inc a
	ld (ix+V_PB+4),a
	xor a
	ld (ix+V_FRAMES),a
	ld (ix+V_FLOOR),a
	EG_PTR(EG_FRAMES)
	ld (ix+V_FSP),l
	ld (ix+V_FSP+1),h
eu_loop:
	EG_AT(0)
	call eg_deref
	ret nz
	EG_AT(1)
	call eg_deref
	ret nz
	call eg_visit
	ret nz
	ld l,(ix+V_PA)
	ld h,(ix+V_PA+1)
	ld e,(ix+V_PB)
	ld d,(ix+V_PB+1)
	or a
	push hl
	sbc hl,de
	pop hl
	jp z,eu_samenode
	ld c,(hl)
	ld a,(de)
	ld b,a
	ld a,c
	cp $FF
	jr z,eu_a_unk
	ld a,b
	cp $FF
	jp z,eu_b_unk
	ld a,c
	cp b
	jp nz,eu_clash
	cp $80
	jr nc,eu_var
	call eg_arity_of
	push af
	EG_AT(0)
	inc hl
	inc hl
	pop af
	push af
	call eg_nadd
	EG_AT(1)
	inc hl
	inc hl
	pop af
	call eg_nadd
	EG_AT(0)
	ld a,1
	call eg_padv
	EG_AT(1)
	ld a,1
	call eg_padv
	jp eu_next
eu_var:
	ld a,1
	jp eu_leaf
eu_samenode:
	call eg_skip
	ld (ix+V_PA),l
	ld (ix+V_PA+1),h
	ld (ix+V_PB),l
	ld (ix+V_PB+1),h
	jp eu_consume
eu_a_unk:
	ld a,b
	cp $FF
	jr nz,eu_bind_a
	inc hl
	inc de
	ld a,(de)
	cp (hl)
	jr z,eu_leaf2
	bit 1,(ix+V_MODE)
	jp nz,eu_clash
eu_bind_a:
	bit 1,(ix+V_MODE)
	jp nz,eu_clash
	ld l,(ix+V_PA)
	ld h,(ix+V_PA+1)
	inc hl
	ld a,(hl)
	ld l,(ix+V_PB)
	ld h,(ix+V_PB+1)
	call eg_occurs_in
	ret nz
	ld l,(ix+V_PA)
	ld h,(ix+V_PA+1)
	inc hl
	ld a,(hl)
	ld e,(ix+V_PB)
	ld d,(ix+V_PB+1)
	call eg_bind_set
	ld l,(ix+V_PB)
	ld h,(ix+V_PB+1)
	call eg_skip
	ld (ix+V_PB),l
	ld (ix+V_PB+1),h
	EG_AT(0)
	ld a,2
	call eg_padv
	jr eu_consume
eu_leaf2:
	ld a,2
	jr eu_leaf
eu_b_unk:
	bit 1,(ix+V_MODE)
	jp nz,eu_clash
	ld l,(ix+V_PB)
	ld h,(ix+V_PB+1)
	inc hl
	ld a,(hl)
	ld l,(ix+V_PA)
	ld h,(ix+V_PA+1)
	call eg_occurs_in
	ret nz
	ld l,(ix+V_PB)
	ld h,(ix+V_PB+1)
	inc hl
	ld a,(hl)
	ld e,(ix+V_PA)
	ld d,(ix+V_PA+1)
	call eg_bind_set
	ld l,(ix+V_PA)
	ld h,(ix+V_PA+1)
	call eg_skip
	ld (ix+V_PA),l
	ld (ix+V_PA+1),h
	EG_AT(1)
	ld a,2
	call eg_padv
	jr eu_consume
eu_leaf:
	push af
	EG_AT(0)
	pop af
	push af
	call eg_padv
	EG_AT(1)
	pop af
	call eg_padv
eu_consume:
	EG_AT(0)
	inc hl
	inc hl
	xor a
	call eg_nadd
	EG_AT(1)
	inc hl
	inc hl
	xor a
	call eg_nadd
eu_next:
	call eg_pops
	ld a,(ix+V_PA+2)
	or (ix+V_PA+3)
	ld c,a
	ld a,(ix+V_PB+2)
	or (ix+V_PB+3)
	ld b,a
	ld a,(ix+V_FRAMES)
	or a
	jp nz,eu_loop
	ld a,c
	or a
	jr nz,eu_a_left
	ld a,b
	or a
	ret z
	jr eu_clash
eu_a_left:
	ld a,b
	or a
	jp nz,eu_loop
eu_clash:
	ld a,EG_CONSTRUCTOR
	or a
	ret

; Unification, the occurs check, equality and rolling back. Terms are scanned in preorder by
; cursors. A cursor is a side block of 6 bytes: its address (2), the subtrees still pending in
; its context (2) and its tag (1). Reaching a term through a bound unknown pushes a frame of 5
; bytes (the cursor's return address, its pending count less the unknown, its tag) and the
; cursor goes on in the binding with one subtree pending; the frame pops when that count is 0.

; out: HL = the side block of tag A (0 side A, 1 side B, 2 occurs). Destroys A, DE.
eg_side:
	ld e,a
	add a,a
	add a,e
	add a,a
	ld e,a
	ld d,0
	push ix
	pop hl
	add hl,de
	ld de,V_PA
	add hl,de
	ret

; HL = the side block of tag k (0 side A, 1 side B, 2 occurs), destroying DE.
#macro EG_AT(k)
	push ix
	pop hl
	ld de,V_PA + (6 * k)
	add hl,de
#endmacro

; in: A = an unknown's id. out: BC = its binding as an offset, 0 when unbound. Keeps DE.
eg_bind_of:
	ld l,a
	ld h,0
	ld b,h
	ld c,l
	add hl,hl
	add hl,bc
	push de
	EG_LDE(0)
	add hl,de
	ld de,EG_UNK
	add hl,de
	ld c,(hl)
	inc hl
	ld b,(hl)
	pop de
	ret

; in: A = a syntax index. out: A = its arity. Keeps HL, DE.
eg_arity_of:
	push hl
	push de
	ld l,a
	ld h,0
	EG_LDE(0)
	add hl,de
	ld de,EG_ARITY
	add hl,de
	ld a,(hl)
	pop de
	pop hl
	ret

; Counts a visit. out: Z, or NZ and EG_TOO_LARGE past EG_MAX_VISITS.
eg_visit:
	ld l,(ix+V_VISITS)
	ld h,(ix+V_VISITS+1)
	inc hl
	ld (ix+V_VISITS),l
	ld (ix+V_VISITS+1),h
	ld a,h
	cp EG_MAX_VISITS >> 8
	jr c,ev_ok
	jr nz,ev_big
	ld a,l
	or a
	jr nz,ev_big
ev_ok:
	xor a
	ret
ev_big:
	ld a,EG_TOO_LARGE
	or a
	ret

; in: HL = the pending count of a side, A = the arity of the node it consumes. The count becomes
; itself + A - 1. Keeps HL.
eg_nadd:
	ld c,(hl)
	inc hl
	ld b,(hl)
	ld e,a
	ld d,0
	push hl
	ld h,b
	ld l,c
	add hl,de
	dec hl
	ex de,hl
	pop hl
	ld (hl),d
	dec hl
	ld (hl),e
	ret

; in: HL = a cursor's address field, A = bytes. Adds A to it.
eg_padv:
	ld e,(hl)
	inc hl
	ld d,(hl)
	add a,e
	ld e,a
	ld a,d
	adc a,0
	ld d,a
	ld (hl),d
	dec hl
	ld (hl),e
	ret

; in: HL = a side block. Follows the unknowns bound at its cursor to their terms. The first hop
; pushes a frame and counts it against EG_MAX_FRAMES; a chain costs one. out: Z, or NZ and A =
; EG_TOO_LARGE.
eg_deref:
	ld (ix+V_TMP+2),l
	ld (ix+V_TMP+3),h
	ld e,(hl)
	inc hl
	ld d,(hl)
	xor a
	ld (ix+V_TMP),a
ed_look:
	ld a,(de)
	cp $FF
	jr nz,ed_end
	inc de
	ld a,(de)
	dec de
	call eg_bind_of
	ld a,b
	or c
	jr z,ed_end
	EG_LHL(0)
	add hl,bc
	ld a,(ix+V_TMP)
	or a
	jr nz,ed_hop
	inc a
	ld (ix+V_TMP),a
	inc (ix+V_FRAMES)
	ld a,(ix+V_FRAMES)
	cp EG_MAX_FRAMES + 1
	jr nc,ed_big
	push hl
	ld l,(ix+V_FSP)
	ld h,(ix+V_FSP+1)
	inc de
	inc de
	ld (hl),e
	inc hl
	ld (hl),d
	inc hl
	ld e,(ix+V_TMP+2)
	ld d,(ix+V_TMP+3)
	inc de
	inc de
	ex de,hl
	ld c,(hl)
	inc hl
	ld b,(hl)
	dec bc
	ld (hl),0
	dec hl
	ld (hl),1
	inc hl
	inc hl
	ld a,(hl)
	ex de,hl
	ld (hl),c
	inc hl
	ld (hl),b
	inc hl
	ld (hl),a
	inc hl
	ld (ix+V_FSP),l
	ld (ix+V_FSP+1),h
	pop de
	jr ed_look
ed_hop:
	ex de,hl
	jr ed_look
ed_end:
	ld l,(ix+V_TMP+2)
	ld h,(ix+V_TMP+3)
	ld (hl),e
	inc hl
	ld (hl),d
	xor a
	ret
ed_big:
	ld a,EG_TOO_LARGE
	or a
	ret

; Pops each frame above V_FLOOR whose side has no subtree pending, restoring the side.
eg_pops:
	ld a,(ix+V_FRAMES)
	cp (ix+V_FLOOR)
	ret z
	ld l,(ix+V_FSP)
	ld h,(ix+V_FSP+1)
	ld bc,-5
	add hl,bc
	push hl
	ld de,4
	add hl,de
	ld a,(hl)
	call eg_side
	inc hl
	inc hl
	ld a,(hl)
	inc hl
	or (hl)
	jr nz,ep_stay
	dec hl
	dec hl
	dec hl
	ex de,hl
	pop hl
	ld bc,4
	ldir
	ld l,(ix+V_FSP)
	ld h,(ix+V_FSP+1)
	ld bc,-5
	add hl,bc
	ld (ix+V_FSP),l
	ld (ix+V_FSP+1),h
	dec (ix+V_FRAMES)
	jr eg_pops
ep_stay:
	pop hl
	ret

; in: HL = a term. out: HL = the end of it as stored, no unknown followed. Destroys A, BC, DE.
eg_skip:
	push hl
	EG_PTR(EG_ARITY)
	ex de,hl
	pop hl
	ld bc,1
sk_loop:
	ld a,(hl)
	inc hl
	cp $FF
	jr z,sk_unk
	cp $80
	jr nc,sk_leaf
	push hl
	ld l,a
	ld h,0
	add hl,de
	ld a,(hl)
	pop hl
	or a
	jr z,sk_leaf
	dec a
	add a,c
	ld c,a
	jr nc,sk_check
	inc b
	jr sk_check
sk_unk:
	inc hl
sk_leaf:
	dec bc
sk_check:
	ld a,b
	or c
	jr nz,sk_loop
	ret

; in: A = an unknown's id, DE = a term. Binds the unknown to the term and, for an unknown that
; was there before the step, notes it on the trail. Destroys all but IX.
eg_bind_set:
	ld (ix+V_TMP+1),a
	push de
	ld l,a
	ld h,0
	ld b,h
	ld c,l
	add hl,hl
	add hl,bc
	EG_LDE(0)
	add hl,de
	ld de,EG_UNK
	add hl,de
	pop de
	push hl
	EG_LHL(0)
	ex de,hl
	or a
	sbc hl,de
	pop de
	ld a,l
	ld (de),a
	inc de
	ld a,h
	ld (de),a
	ld a,(ix+V_TMP+1)
	cp (ix+V_MARK_UNK)
	ret nc
	EG_PTR(EG_TRAIL)
	ld e,(ix+V_TRAIL)
	ld d,0
	add hl,de
	ld a,(ix+V_TMP+1)
	ld (hl),a
	inc (ix+V_TRAIL)
	ret

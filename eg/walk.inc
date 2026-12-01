; The scan of a condition's terms and the occurs check.

; in: HL = an unknown leaf. out: NZ and DE = its binding as an offset, or Z when it is unbound.
; Keeps BC and HL.
ew_bound:
	inc hl
	ld e,(hl)
	dec hl
	ld d,0
	push hl
	ld h,d
	ld l,e
	add hl,hl
	add hl,de
	ld de,(EG_BASE)
	add hl,de
	ld de,EG_UNK
	add hl,de
	ld e,(hl)
	inc hl
	ld d,(hl)
	pop hl
	ld a,d
	or e
	ret

; in: HL = a term, V_WMODE = 0 to look for the unknown V_OCCID, 1 to stop at any unknown, 2 to
; stop at any unknown and set each variable met in the set at V_SETP. Scans the term following
; bindings: HL is the cursor and BC the subtrees still pending in its context; a bound unknown
; reached pushes a frame of 4 bytes (the cursor after the unknown, the pending count less it), and
; a chain of them costs one. out: A = 0 when it ran to the end, 1 when it stopped at an unknown, or
; EG_TOO_LARGE. Frames and visits count as in unify; the frames it pushes are gone on every exit.
eg_walk:
	ld a,(ix+V_FRAMES)
	ld (ix+V_SAVEF),a
	ld e,(ix+V_FSP)
	ld d,(ix+V_FSP+1)
	ld (ix+V_SAVEFSP),e
	ld (ix+V_SAVEFSP+1),d
	ld bc,1
ew_loop:
	ld a,(hl)
	cp $FF
	jr nz,ew_visit
	call ew_bound
	jr z,ew_visit
	ld a,(ix+V_FRAMES)
	cp EG_MAX_FRAMES
	jp nc,ew_big
	inc (ix+V_FRAMES)
	push de
	ld e,(ix+V_FSP)
	ld d,(ix+V_FSP+1)
	inc hl
	inc hl
	ex de,hl
	ld (hl),e
	inc hl
	ld (hl),d
	inc hl
	dec bc
	ld (hl),c
	inc hl
	ld (hl),b
	inc hl
	ld (ix+V_FSP),l
	ld (ix+V_FSP+1),h
	pop de
	ld bc,1
ew_hop:
	ld hl,(EG_BASE)
	add hl,de
	ld a,(hl)
	cp $FF
	jr nz,ew_visit
	call ew_bound
	jr nz,ew_hop
ew_visit:
	ld e,(ix+V_VISITS)
	ld d,(ix+V_VISITS+1)
	inc de
	ld (ix+V_VISITS),e
	ld (ix+V_VISITS+1),d
	ld a,d
	cp EG_MAX_VISITS >> 8
	jr c,ew_ok
	jr nz,ew_big
	ld a,e
	or a
	jr nz,ew_big
ew_ok:
	ld a,(hl)
	cp $FF
	jr z,ew_unk
	cp $80
	jr nc,ew_var
	push hl
	ld l,a
	ld h,0
	ld de,(EG_BASE)
	add hl,de
	ld de,EG_ARITY
	add hl,de
	ld a,(hl)
	pop hl
	inc hl
	or a
	jr z,ew_consume
	dec a
	add a,c
	ld c,a
	jp nc,ew_loop
	inc b
	jp ew_loop
ew_var:
	ld d,a
	ld a,(ix+V_WMODE)
	cp 2
	jr nz,ew_vnext
	push hl
	push bc
	ld a,d
	sub $80
	call eg_setbit
	pop bc
	pop hl
ew_vnext:
	inc hl
ew_consume:
	dec bc
ew_after:
	ld a,b
	or c
	jp nz,ew_loop
ew_pop:
	ld a,(ix+V_FRAMES)
	cp (ix+V_SAVEF)
	jr z,ew_end
	dec (ix+V_FRAMES)
	ld l,(ix+V_FSP)
	ld h,(ix+V_FSP+1)
	dec hl
	ld b,(hl)
	dec hl
	ld c,(hl)
	dec hl
	ld d,(hl)
	dec hl
	ld e,(hl)
	ld (ix+V_FSP),l
	ld (ix+V_FSP+1),h
	ex de,hl
	jr ew_after
ew_unk:
	ld a,(ix+V_WMODE)
	or a
	jr nz,ew_stop
	inc hl
	ld a,(hl)
	cp (ix+V_OCCID)
	jr z,ew_stop
	inc hl
	jr ew_consume
ew_end:
	xor a
	jr ew_leave
ew_stop:
	ld a,1
	jr ew_leave
ew_big:
	ld a,EG_TOO_LARGE
ew_leave:
	push af
	ld a,(ix+V_SAVEF)
	ld (ix+V_FRAMES),a
	ld l,(ix+V_SAVEFSP)
	ld h,(ix+V_SAVEFSP+1)
	ld (ix+V_FSP),l
	ld (ix+V_FSP+1),h
	pop af
	or a
	ret

; in: A = a variable index. Sets its bit in the 16 bytes at V_SETP.
eg_setbit:
	ld c,a
	ld l,(ix+V_SETP)
	ld h,(ix+V_SETP+1)
	rrca
	rrca
	rrca
	and $1F
	ld e,a
	ld d,0
	add hl,de
	ld a,c
	and 7
	ld b,a
	ld a,1
	jr z,sb_have
sb_shift:
	add a,a
	djnz sb_shift
sb_have:
	or (hl)
	ld (hl),a
	ret

; in: A = an unknown's id, HL = a term. out: Z when the unknown does not occur in the term, NZ and
; A = EG_OCCURS when it does, or EG_TOO_LARGE.
eg_occurs_in:
	ld (ix+V_OCCID),a
	ld (ix+V_WMODE),0
	call eg_walk
	cp 1
	jr z,eoc_found
	or a
	ret
eoc_found:
	ld a,EG_OCCURS
	or a
	ret

; What the screens, the scan and the finish read from a session: a goal's entry, the counts, a
; term as bytes, the goal that follows another, the unknowns still unbound and a hypothesis's term.

; in: IX = the workspace, A = a goal. out: A = 0, Z, HL = the address of its 7 byte entry; or
; EG_NO_SESSION or EG_NO_GOAL. Destroys the rest but IY.
eg_goal:
	ld (EG_BASE),ix
	ld c,a
	ld a,(ix+V_STATE)
	cp EG_LIVE
	jp nz,ea_no_session
	ld a,c
	cp (ix+V_NGOAL)
	jp nc,ea_no_goal
	call eg_goal_ptr
	xor a
	ret

; in: IX = the workspace. out: A = 0, Z, B = goals, C = unknowns, D = goals open, E = conditions,
; HL = heap bytes used; or EG_NO_SESSION. Destroys the rest but IY.
eg_counts:
	ld a,(ix+V_STATE)
	cp EG_LIVE
	jp nz,ea_no_session
	ld l,(ix+V_HEAP)
	ld h,(ix+V_HEAP+1)
	ld de,-EG_HEAP
	add hl,de
	ld b,(ix+V_NGOAL)
	ld c,(ix+V_NUNK)
	ld d,(ix+V_NOPEN)
	ld e,(ix+V_NCOND)
	xor a
	ret

; in: IX = the workspace. out: A = 0, Z, B = how many of the unknowns made so far are not bound,
; 0 to 255; or EG_NO_SESSION, NZ. Reads the unknown table and the variables V_STATE and V_NUNK and
; writes nothing. Destroys the rest but IY.
eg_unbound:
	ld a,(ix+V_STATE)
	cp EG_LIVE
	jp nz,ea_no_session
	push ix
	pop hl
	ld de,EG_UNK
	add hl,de
	ld c,(ix+V_NUNK)
	ld b,0
	inc c
	jr eub_next
eub_loop:
	ld a,(hl)
	inc hl
	or (hl)
	inc hl
	inc hl
	jr nz,eub_next
	inc b
eub_next:
	dec c
	jr nz,eub_loop
	xor a
	ret

; in: IX = the workspace, A = the index of one of the theorem's essential hypotheses. out: A = 0,
; Z, HL = the hypothesis's term as an offset, which eg_resolve takes unchanged in HL, and B = the
; number of hypotheses; or EG_NO_HYP, NZ, for an index at or past the count, with B = the count and
; HL undefined; or EG_NO_SESSION, NZ. Reads the hypotheses table and writes nothing. Destroys the
; rest but IY.
eg_hyp:
	ld c,a
	ld a,(ix+V_STATE)
	cp EG_LIVE
	jp nz,ea_no_session
	ld b,(ix+V_NHYP)
	ld a,c
	cp b
	jr nc,ehy_none
	ld l,a
	ld h,0
	add hl,hl
	ld de,EG_HYPS
	add hl,de
	push ix
	pop de
	add hl,de
	ld e,(hl)
	inc hl
	ld d,(hl)
	ex de,hl
	xor a
	ret
ehy_none:
	ld a,EG_NO_HYP
	or a
	ret

; in: IX = the workspace, HL = the offset of a term as a goal or an unknown stores it, DE = where
; to write, BC = the most bytes to write. Writes the term in preorder with each bound unknown
; replaced by its binding; an unbound unknown stays the leaf FFh and its id. out: A = 0, Z,
; BC = the bytes written; EG_TOO_LARGE, NZ, when the term passes BC bytes (the bytes before that
; are written, no more) or reaches more than EG_MAX_FRAMES bindings that are not the last subterm
; of their context; EG_NO_TERM for an offset outside the heap's used bytes; EG_NO_SESSION. Writes
; nothing in the workspace but the variables and the frame area. Destroys the rest but IY.
eg_resolve:
	ld (EG_BASE),ix
	ld a,(ix+V_STATE)
	cp EG_LIVE
	jp nz,ea_no_session
	ld (ix+V_PB),e
	ld (ix+V_PB+1),d
	ld (ix+V_PB+2),c
	ld (ix+V_PB+3),b
	ld (ix+V_PB+4),e
	ld (ix+V_PB+5),d
	ld de,EG_HEAP
	or a
	sbc hl,de
	jp c,er_no_term
	add hl,de
	ld e,(ix+V_HEAP)
	ld d,(ix+V_HEAP+1)
	or a
	sbc hl,de
	jp nc,er_no_term
	add hl,de
	EG_LDE(0)
	add hl,de
	ld (ix+V_PA),l
	ld (ix+V_PA+1),h
	ld (ix+V_PA+2),1
	ld (ix+V_PA+3),0
	xor a
	ld (ix+V_PC),a
	EG_PTR(EG_FRAMES)
	ld (ix+V_PC+1),l
	ld (ix+V_PC+2),h
er_loop:
	ld a,(ix+V_PA+2)
	or (ix+V_PA+3)
	jr nz,er_node
	ld a,(ix+V_PC)
	or a
	jp z,er_finish
	dec a
	ld (ix+V_PC),a
	ld l,(ix+V_PC+1)
	ld h,(ix+V_PC+2)
	ld de,-4
	add hl,de
	ld (ix+V_PC+1),l
	ld (ix+V_PC+2),h
	ld a,(hl)
	ld (ix+V_PA),a
	inc hl
	ld a,(hl)
	ld (ix+V_PA+1),a
	inc hl
	ld a,(hl)
	ld (ix+V_PA+2),a
	inc hl
	ld a,(hl)
	ld (ix+V_PA+3),a
	jr er_loop
er_node:
	ld e,(ix+V_PA)
	ld d,(ix+V_PA+1)
	ld a,(de)
	cp $FF
	jr nz,er_plain
	inc de
	ld a,(de)
	ld (ix+V_TMP+1),a
	call eg_bind_of
	ld a,b
	or c
	jr nz,er_bound
	ld a,$FF
	call er_put
	ret nz
	ld a,(ix+V_TMP+1)
	call er_put
	ret nz
	xor a
	ld b,2
	jr er_adv
er_bound:
	ld l,(ix+V_PA+2)
	ld h,(ix+V_PA+3)
	dec hl
	ld a,h
	or l
	jr z,er_follow
	push bc
	ld a,(ix+V_PC)
	cp EG_MAX_FRAMES
	jr nc,er_big_pop
	inc a
	ld (ix+V_PC),a
	push hl
	inc de
	push de
	ld l,(ix+V_PC+1)
	ld h,(ix+V_PC+2)
	pop de
	ld (hl),e
	inc hl
	ld (hl),d
	inc hl
	pop de
	ld (hl),e
	inc hl
	ld (hl),d
	inc hl
	ld (ix+V_PC+1),l
	ld (ix+V_PC+2),h
	pop bc
er_follow:
	EG_LHL(0)
	add hl,bc
	ld (ix+V_PA),l
	ld (ix+V_PA+1),h
	ld (ix+V_PA+2),1
	ld (ix+V_PA+3),0
	jp er_loop
er_plain:
	ld (ix+V_TMP),a
	call er_put
	ret nz
	ld a,(ix+V_TMP)
	ld b,1
	cp $80
	jr nc,er_one
	call eg_arity_of
	jr er_adv
er_one:
	xor a
er_adv:
	push bc
	push af
	xor a
	call eg_side
	inc hl
	inc hl
	pop af
	call eg_nadd
	xor a
	call eg_side
	pop bc
	ld a,b
	call eg_padv
	jp er_loop
er_finish:
	ld l,(ix+V_PB)
	ld h,(ix+V_PB+1)
	ld e,(ix+V_PB+4)
	ld d,(ix+V_PB+5)
	or a
	sbc hl,de
	ld b,h
	ld c,l
	xor a
	ret
er_big_pop:
	pop bc
	ld a,EG_TOO_LARGE
	or a
	ret
er_no_term:
	ld a,EG_NO_TERM
	or a
	ret

; in: A = a byte. Writes it at the destination if the limit allows. out: Z, or NZ and A =
; EG_TOO_LARGE. Destroys BC, HL.
er_put:
	ld c,a
	ld a,(ix+V_PB+2)
	or (ix+V_PB+3)
	jr z,ep_full
	ld l,(ix+V_PB)
	ld h,(ix+V_PB+1)
	ld (hl),c
	inc hl
	ld (ix+V_PB),l
	ld (ix+V_PB+1),h
	ld l,(ix+V_PB+2)
	ld h,(ix+V_PB+3)
	dec hl
	ld (ix+V_PB+2),l
	ld (ix+V_PB+3),h
	xor a
	ret
ep_full:
	ld a,EG_TOO_LARGE
	or a
	ret

; in: IX = the workspace, A = a goal, FFh for none. out: A = 0, Z, E = the open goal that follows
; it in tree order, wrapping at the end, FFh when none is open. A goal that is still an unbound
; unknown waits behind the others; a goal that is not in the tree counts as none. Uses the trail
; area for a stack of 2 bytes a level. Destroys the rest but IY.
eg_following:
	ld (EG_BASE),ix
	ld c,a
	ld a,(ix+V_STATE)
	cp EG_LIVE
	jp nz,ea_no_session
	ld (ix+V_PA),c
	ld a,c
	cp (ix+V_NGOAL)
	ld a,0
	rla
	ld (ix+V_PA+1),a
	ld a,$FF
	ld (ix+V_PA+2),a
	ld (ix+V_PA+3),a
	ld (ix+V_PA+4),a
	ld (ix+V_PA+5),a
	EG_PTR(EG_TRAIL)
	ld (ix+V_PB),l
	ld (ix+V_PB+1),h
	ld (ix+V_PC),0
fo_visit:
	ld a,(ix+V_PC)
	call eg_goal_ptr
	inc hl
	inc hl
	ld a,(hl)
	ld (ix+V_PC+1),a
	and 3
	jr nz,fo_after
	dec hl
	dec hl
	ld e,(hl)
	inc hl
	ld d,(hl)
	EG_LHL(0)
	add hl,de
	call fo_bare
	push af
	ld a,(ix+V_PA+1)
	add a,a
	add a,3
	call fo_note
	pop af
	jr c,fo_after
	ld a,(ix+V_PA+1)
	add a,a
	add a,2
	call fo_note
fo_after:
	ld a,(ix+V_PC)
	cp (ix+V_PA)
	jr nz,fo_down
	ld (ix+V_PA+1),0
fo_down:
	ld a,(ix+V_PC+1)
	srl a
	srl a
	jr z,fo_pop
	ld b,a
	ld a,(ix+V_PC)
	call eg_goal_ptr
	ld de,6
	add hl,de
	ld c,(hl)
	ld a,b
	dec a
	jr z,fo_single
	ld a,b
	add a,c
	ld e,a
	ld d,c
	inc d
	ld l,(ix+V_PB)
	ld h,(ix+V_PB+1)
	ld (hl),d
	inc hl
	ld (hl),e
	inc hl
	ld (ix+V_PB),l
	ld (ix+V_PB+1),h
fo_single:
	ld (ix+V_PC),c
	jr fo_visit
fo_pop:
	ld l,(ix+V_PB)
	ld h,(ix+V_PB+1)
	push hl
	EG_PTR(EG_TRAIL)
	pop de
	or a
	sbc hl,de
	jr z,fo_done
	ex de,hl
	dec hl
	ld e,(hl)
	dec hl
	ld d,(hl)
	ld (ix+V_PC),d
	inc d
	ld a,d
	cp e
	jr z,fo_drop
	ld (hl),d
	jp fo_visit
fo_drop:
	ld (ix+V_PB),l
	ld (ix+V_PB+1),h
	jp fo_visit
fo_done:
	ld e,(ix+V_PA+2)
	ld a,e
	inc a
	jr nz,fo_ok
	ld e,(ix+V_PA+4)
	ld a,e
	inc a
	jr nz,fo_ok
	ld e,(ix+V_PA+3)
	ld a,e
	inc a
	jr nz,fo_ok
	ld e,(ix+V_PA+5)
fo_ok:
	xor a
	ret

; in: HL = the address of a term. out: carry set when it is an unbound unknown after following the
; bindings. Destroys A, BC, DE, HL.
fo_bare:
	ld a,(hl)
	cp $FF
	jr nz,fb_no
	inc hl
	ld a,(hl)
	call eg_bind_of
	ld a,b
	or c
	jr z,fb_yes
	EG_LHL(0)
	add hl,bc
	jr fo_bare
fb_no:
	or a
	ret
fb_yes:
	scf
	ret

; in: A = a slot of the six bytes at V_PA. Sets it to the goal being visited when it is FFh.
; Destroys A, DE, HL.
fo_note:
	ld e,a
	ld d,0
	push ix
	pop hl
	add hl,de
	ld de,V_PA
	add hl,de
	ld a,(hl)
	inc a
	ret nz
	ld a,(ix+V_PC)
	ld (hl),a
	ret

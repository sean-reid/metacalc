; The marks a step comes back to, rolling back, conditions, and the checks after a unification.

; HL = base + offset of the workspace, destroying DE.
#macro EG_VP(off)
	push ix
	pop hl
	ld de,off
	add hl,de
#endmacro

; in: A = a goal's id. out: HL = its entry. Destroys DE.
eg_goal_ptr:
	ld l,a
	ld h,0
	ld d,h
	ld e,l
	add hl,hl
	add hl,hl
	add hl,hl
	or a
	sbc hl,de
	EG_LDE(0)
	add hl,de
	ld de,EG_GOALS
	add hl,de
	ret

; Notes the counts, the heap top, the open goal count and the entry of goal V_GOALID, and empties
; the trail.
eg_marks:
	ld a,(ix+V_NGOAL)
	ld (ix+V_MARK_GOAL),a
	ld a,(ix+V_NUNK)
	ld (ix+V_MARK_UNK),a
	ld l,(ix+V_HEAP)
	ld h,(ix+V_HEAP+1)
	ld (ix+V_MARK_HEAP),l
	ld (ix+V_MARK_HEAP+1),h
	ld a,(ix+V_NCOND)
	ld (ix+V_MARK_COND),a
	ld a,(ix+V_NOPEN)
	ld (ix+V_MARK_NOPEN),a
	xor a
	ld (ix+V_TRAIL),a
	ld a,(ix+V_GOALID)
	call eg_goal_ptr
	push hl
	EG_VP(V_MARK_ENTRY)
	ex de,hl
	pop hl
	ld bc,7
	ldir
	ret

; Puts back what eg_marks noted: the bindings made to older unknowns, the counts, the heap top
; and the goal's entry. The bytes above the tops of the tables stay as the step left them.
eg_rollback:
	ld a,(ix+V_TRAIL)
rb_loop:
	or a
	jr z,eg_rb_done
	dec a
	ld (ix+V_TRAIL),a
	push af
	EG_PTR(EG_TRAIL)
	pop af
	ld e,a
	ld d,0
	add hl,de
	ld a,(hl)
	ld l,a
	ld h,0
	ld d,h
	ld e,l
	add hl,hl
	add hl,de
	EG_LDE(0)
	add hl,de
	ld de,EG_UNK
	add hl,de
	xor a
	ld (hl),a
	inc hl
	ld (hl),a
	ld a,(ix+V_TRAIL)
	jr rb_loop
eg_rb_done:
	ld a,(ix+V_MARK_GOAL)
	ld (ix+V_NGOAL),a
	ld a,(ix+V_MARK_UNK)
	ld (ix+V_NUNK),a
	ld l,(ix+V_MARK_HEAP)
	ld h,(ix+V_MARK_HEAP+1)
	ld (ix+V_HEAP),l
	ld (ix+V_HEAP+1),h
	ld a,(ix+V_MARK_COND)
	ld (ix+V_NCOND),a
	ld a,(ix+V_MARK_NOPEN)
	ld (ix+V_NOPEN),a
	ld a,(ix+V_GOALID)
	call eg_goal_ptr
	push hl
	EG_VP(V_MARK_ENTRY)
	pop de
	ld bc,7
	ldir
	ret

; in: A = the unknown id. out: HL = a 2 byte leaf FFh, id in the variables. Destroys DE.
eg_leaf:
	ld (ix+V_LEAF+1),a
	ld (ix+V_LEAF),$FF
	EG_VP(V_LEAF)
	ret

; in: A = a condition's number, HL = a set of bits. out: HL = the byte holding its bit, A = the
; bit alone. Destroys B, C, DE.
eg_setpos:
	ld c,a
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
	ret z
sp_shift:
	add a,a
	djnz sp_shift
	ret

; The distinct variable check of the model: for each stored condition in order that no step has
; found ground and held, whether its two terms are ground, then whether they share a variable or
; hold a pair the theorem does not declare. A step that bound no unknown older than itself looks
; only at the conditions it made. See the header for the visits. A condition found ground and
; held is noted in EG_NEWDONE and V_FOUND; eg_done_commit keeps it once the step is accepted.
; out: Z, or NZ and A = EG_DISTINCT, EG_TOO_LARGE or, while eg_finish runs (V_FACT) and the budget is spent between two conditions, EG_MORE.
eg_dv:
	xor a
	ld (ix+V_FOUND),a
	ld a,(ix+V_TRAIL)
	or a
	ld a,0
	jr nz,dv_from
	ld a,(ix+V_MARK_COND)
dv_from:
	ld (ix+V_STEP),a
dv_next:
	ld a,(ix+V_STEP)
	cp (ix+V_NCOND)
	jr nz,dv_cond
	xor a
	ret
dv_cond:
	EG_PTR(EG_DONE)
	call eg_setpos
	and (hl)
	jp nz,dv_passed
	ld a,(ix+V_STEP)
	ld e,a
	ld d,0
	push de
	EG_PTR(EG_COND)
	pop de
	add hl,de
	add hl,de
	ld a,(hl)
	inc hl
	ld b,(hl)
	ld (ix+V_PAIRCNT),b
	push af
	call eg_bind_of
	ld a,b
	or c
	jr nz,dv_walk_a
	pop af
	call eg_visit
	ret nz
	jp eg_dv_skip
dv_walk_a:
	pop af
	call eg_leaf
	ld (ix+V_WMODE),1
	call eg_walk
	jr z,dv_a_ground
	cp 1
	jp z,eg_dv_skip
	ret
dv_a_ground:
	ld a,(ix+V_PAIRCNT)
	call eg_leaf
	ld (ix+V_WMODE),1
	call eg_walk
	jr z,dv_both
	cp 1
	jp z,eg_dv_skip
	ret
dv_both:
	EG_PTR(EG_VSET)
	push hl
	ld b,EG_VSET_SIZE
	xor a
dv_clear:
	ld (hl),a
	inc hl
	djnz dv_clear
	pop hl
	ld (ix+V_SETP),l
	ld (ix+V_SETP+1),h
	ld a,(ix+V_STEP)
	call eg_cond_ids
	ld a,b
	push af
	ld a,c
	call eg_leaf
	ld (ix+V_WMODE),2
	call eg_walk
	jr z,dv_a_set
	pop bc
	ret
dv_a_set:
	ld l,(ix+V_SETP)
	ld h,(ix+V_SETP+1)
	ld de,16
	add hl,de
	ld (ix+V_SETP),l
	ld (ix+V_SETP+1),h
	pop af
	call eg_leaf
	ld (ix+V_WMODE),2
	call eg_walk
	ret nz
	call eg_pair_check
	ret nz
	call eg_note_done
eg_dv_skip:
	inc (ix+V_STEP)
	ld a,(ix+V_FACT)
	or a
	jp z,dv_next
	call eg_dv_tick
	jp z,dv_next
	ld a,EG_MORE
	or a
	ret
dv_passed:
	inc (ix+V_STEP)
	jp dv_next

; Notes condition V_STEP in EG_NEWDONE, which the first note of a step empties as far as the
; conditions go.
eg_note_done:
	ld a,(ix+V_FOUND)
	or a
	jr nz,nd_set
	inc (ix+V_FOUND)
	ld a,(ix+V_NCOND)
	add a,7
	rrca
	rrca
	rrca
	and $1F
	ld b,a
	EG_PTR(EG_NEWDONE)
	xor a
nd_clear:
	ld (hl),a
	inc hl
	djnz nd_clear
nd_set:
	EG_PTR(EG_NEWDONE)
	ld a,(ix+V_STEP)
	call eg_setpos
	or (hl)
	ld (hl),a
	ret

; Keeps the conditions the check of an accepted step found ground and held. Destroys all but IX.
eg_done_commit:
	ld a,(ix+V_FOUND)
	or a
	ret z
	ld a,(ix+V_NCOND)
	add a,7
	rrca
	rrca
	rrca
	and $1F
	ld b,a
	EG_PTR(EG_NEWDONE)
	push hl
	EG_PTR(EG_DONE)
	pop de
dc_or:
	ld a,(de)
	or (hl)
	ld (hl),a
	inc hl
	inc de
	djnz dc_or
	ret

; in: A = a condition's number. out: C = its first unknown, B = its second. Destroys DE, HL.
eg_cond_ids:
	ld e,a
	ld d,0
	push de
	EG_PTR(EG_COND)
	pop de
	add hl,de
	add hl,de
	ld c,(hl)
	inc hl
	ld b,(hl)
	ret

; in: DE = a 16 byte set, C = an index. out: C = the first member at or above it, 128 when none.
; Destroys A, B, HL.
eg_nextbit:
	ld a,c
	cp 128
	ret nc
	rrca
	rrca
	rrca
	and $1F
	ld l,a
	ld h,0
	add hl,de
	ld a,c
	and 7
	ld b,a
	ld a,(hl)
	inc b
	dec b
	jr z,nb_chk
nb_sh:
	srl a
	djnz nb_sh
nb_chk:
	or a
	jr nz,nb_z
nb_next:
	ld a,c
	or 7
	inc a
	ld c,a
	cp 128
	ret nc
	inc hl
	ld a,(hl)
	or a
	jr z,nb_next
nb_z:
	bit 0,a
	ret nz
	srl a
	inc c
	jr nb_z

; in: B = the lower variable, C = the higher. out: Z when the theorem declares the pair, or when
; eg_finish runs and the pair is in the list at EG_RANK. Destroys A, DE, HL.
eg_declared:
	EG_PTR(EG_PAIRS)
	ld e,(ix+V_NPAIR)
	call dc_scan
	ret z
	ld a,(ix+V_FACT)
	or a
	jr z,dc_none
	EG_PTR(EG_RANK)
	ld e,(ix+V_FDUM)
dc_scan:
	ld a,e
	or a
	jr z,dc_none
dc_loop:
	ld a,(hl)
	inc hl
	cp b
	ld a,(hl)
	inc hl
	jr nz,dc_next
	cp c
	ret z
dc_next:
	dec e
	jr nz,dc_loop
dc_none:
	ld a,1
	or a
	ret

; The two sets of a ground condition are at V_SETP - 16 and V_SETP. out: Z, or NZ and A =
; EG_DISTINCT for a shared variable or an undeclared pair, EG_TOO_LARGE past the visit cap.
eg_pair_check:
	ld l,(ix+V_SETP)
	ld h,(ix+V_SETP+1)
	ld de,-16
	add hl,de
	ld (ix+V_RETURN),l
	ld (ix+V_RETURN+1),h
	ld de,16
	add hl,de
	ex de,hl
	ld l,(ix+V_RETURN)
	ld h,(ix+V_RETURN+1)
	ld b,16
pr_and:
	ld a,(de)
	and (hl)
	jr nz,pr_bad
	inc hl
	inc de
	djnz pr_and
	ld (ix+V_TMP),0
pr_x:
	ld c,(ix+V_TMP)
	ld e,(ix+V_RETURN)
	ld d,(ix+V_RETURN+1)
	call eg_nextbit
	ld a,c
	cp 128
	jr nc,pr_ok
	ld (ix+V_TMP),c
	ld (ix+V_TMP+1),0
pr_y:
	ld l,(ix+V_RETURN)
	ld h,(ix+V_RETURN+1)
	ld de,16
	add hl,de
	ex de,hl
	ld c,(ix+V_TMP+1)
	call eg_nextbit
	ld a,c
	cp 128
	jr nc,pr_xnext
	ld (ix+V_TMP+2),c
	call eg_visit
	ret nz
	ld a,(ix+V_TMP)
	ld c,(ix+V_TMP+2)
	cp c
	jr c,pr_lo
	ld b,c
	ld c,a
	jr pr_look
pr_lo:
	ld b,a
pr_look:
	call eg_declared
	jr nz,pr_bad
	ld a,(ix+V_TMP+2)
	inc a
	ld (ix+V_TMP+1),a
	jr pr_y
pr_xnext:
	inc (ix+V_TMP)
	jr pr_x
pr_ok:
	xor a
	ret
pr_bad:
	ld a,EG_DISTINCT
	or a
	ret

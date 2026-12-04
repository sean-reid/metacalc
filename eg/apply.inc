; eg_apply and eg_close.

; in: IX = the workspace, A = a goal, HL = an assertion number, DE = 0 or a hook. out: A = status,
; Z when 0; on 0 also HL = the visits the step made and E = the goals left open.
eg_apply:
	ld (EG_BASE),ix
	ld (ix+V_GOALID),a
	ld (ix+V_ANUM),l
	ld (ix+V_ANUM+1),h
	xor a
	ld (ix+V_VISITS),a
	ld (ix+V_VISITS+1),a
	ld a,(ix+V_STATE)
	cp EG_LIVE
	jp nz,ea_no_session
	ld a,d
	or e
	jr z,ea_unbarred
	ld hl,ea_hooked
	push hl
	push de
	ld l,(ix+V_ANUM)
	ld h,(ix+V_ANUM+1)
	ret
ea_hooked:
	ld ix,(EG_BASE)
	or a
	jp nz,ea_barred
ea_unbarred:
	ld a,(ix+V_GOALID)
	cp (ix+V_NGOAL)
	jp nc,ea_no_goal
	call eg_goal_ptr
	inc hl
	inc hl
	ld a,(hl)
	and 3
	jp nz,ea_not_open
	EG_CALL(eg_lib_assertion_count)
	ret nz
	ld e,(ix+V_ANUM)
	ld d,(ix+V_ANUM+1)
	or a
	sbc hl,de
	jp z,ea_not_assertion
	jp c,ea_not_assertion
	ld l,e
	ld h,d
	EG_CALL(eg_lib_record)
	ret nz
	ld hl,(lr_dnpairs)
	ld e,(ix+V_NCOND)
	ld d,0
	add hl,de
	jp c,ea_library
	EG_TYPECODE(ea_library)
	cp (ix+V_PROV)
	jp nz,ea_not_assertion
	ld e,(ix+V_ANUM)
	ld d,(ix+V_ANUM+1)
	ld l,(ix+V_THEOREM)
	ld h,(ix+V_THEOREM+1)
	or a
	sbc hl,de
	jp z,ea_forward
	jp c,ea_forward
	ld l,(ix+V_ANUM)
	ld h,(ix+V_ANUM+1)
	call eg_item_row
	ret nz
	call eg_save_item
	call eg_head
	jr z,ea_headed
	or a
	ret
ea_headed:
	ld a,(ix+V_GOALID)
	call eg_goal_ptr
	ld e,(hl)
	inc hl
	ld d,(hl)
	EG_LHL(0)
	add hl,de
	ex de,hl
ea_bare:
	ld a,(de)
	cp $FF
	jr nz,ea_pass
	inc de
	ld a,(de)
	dec de
	call eg_bind_of
	ld a,b
	or c
	jp z,ea_bare_goal
	EG_LHL(0)
	add hl,bc
	ex de,hl
	jr ea_bare
ea_pass:
	call eg_pass_headed
	ret nz
	ld a,(ix+V_NGOAL)
	add a,(ix+V_NESS)
	jp c,ea_cap_goals
	cp EG_MAX_GOALS + 1
	jp nc,ea_cap_goals
	ld a,(ix+V_NUNK)
	add a,(ix+V_DCOUNT)
	jp c,ea_cap_unknowns
	ld l,(ix+V_HEAP)
	ld h,(ix+V_HEAP+1)
	ld de,-EG_HEAP
	add hl,de
	ld e,(ix+V_BYTES)
	ld d,(ix+V_BYTES+1)
	add hl,de
	ld e,(ix+V_OCC)
	ld d,(ix+V_OCC+1)
	add hl,de
	ld de,-(EG_MAX_HEAP + 1)
	add hl,de
	jp c,ea_cap_heap
	ld hl,(lr_dnpairs)
	ld e,(ix+V_NCOND)
	ld d,0
	add hl,de
	ld de,-(EG_MAX_CONDS + 1)
	add hl,de
	jp c,ea_cap_conds
	call eg_marks
	call eg_ranks
	ld (ix+V_MODE),1
	call eg_pass_copy
	jp nz,ea_fail
	ld a,(ix+V_GOALID)
	call eg_goal_ptr
	ld e,(hl)
	inc hl
	ld d,(hl)
	EG_LHL(0)
	add hl,de
	push hl
	ld a,(ix+V_NESS)
	ld (ix+V_STEP),a
	call eg_slot
	inc hl
	inc hl
	ld e,(hl)
	inc hl
	ld d,(hl)
	EG_LHL(0)
	add hl,de
	ex de,hl
	pop hl
	ld (ix+V_MODE),0
	call eg_uni
	jp nz,ea_fail
	call eg_goals_made
	ld a,(ix+V_TRY)
	or a
	jp nz,eg_try_close
	call eg_conds_add
	jp nz,ea_fail
	call eg_dv
	jp nz,ea_fail
	call eg_close_equal
	jp nz,ea_fail
	call eg_done_commit
	xor a
	ld (ix+V_TRAIL),a
	jp ea_done

; Notes where the first tree's header is, for eg_pass_copy.
eg_save_item:
	ld l,(ix+V_TOFF)
	ld h,(ix+V_TOFF+1)
	ld a,(ix+V_TOFF+2)
	ld (ix+V_ITEM_OFF),l
	ld (ix+V_ITEM_OFF+1),h
	ld (ix+V_ITEM_OFF+2),a
	ret

; Makes the goals the apply produced and marks the applied goal. The trees' offsets are in
; their slots, V_BASE_ID is the first new unknown.
eg_goals_made:
	ld a,(ix+V_NGOAL)
	ld (ix+V_NEWG),a
	xor a
	ld (ix+V_STEP),a
	ld a,(ix+V_NESS)
	or a
	jr z,gm_applied
gm_loop:
	call eg_slot
	inc hl
	inc hl
	ld c,(hl)
	inc hl
	ld b,(hl)
	ld a,(ix+V_NGOAL)
	call eg_goal_ptr
	ld (hl),c
	inc hl
	ld (hl),b
	inc hl
	xor a
	ld (hl),a
	inc hl
	ld (hl),a
	inc hl
	ld (hl),a
	inc hl
	dec a
	ld (hl),a
	inc hl
	ld (hl),a
	inc (ix+V_NGOAL)
	inc (ix+V_STEP)
	ld a,(ix+V_STEP)
	cp (ix+V_NESS)
	jr nz,gm_loop
gm_applied:
	ld a,(ix+V_GOALID)
	call eg_goal_ptr
	inc hl
	inc hl
	ld a,(ix+V_NESS)
	add a,a
	add a,a
	or 1
	ld (hl),a
	inc hl
	ld a,(ix+V_ANUM)
	ld (hl),a
	inc hl
	ld a,(ix+V_ANUM+1)
	ld (hl),a
	inc hl
	ld a,(ix+V_BASE_ID)
	ld (hl),a
	inc hl
	ld a,(ix+V_NEWG)
	ld (hl),a
	ld a,(ix+V_NOPEN)
	dec a
	add a,(ix+V_NESS)
	ld (ix+V_NOPEN),a
	ret

; Appends a condition for each disjoint pair of the assertion, from the reader's descriptor.
; out: Z, or NZ and A = status.
eg_conds_add:
	ld hl,(lr_dnpairs)
	ld (ix+V_PAIRCNT),l
	ld (ix+V_PAIRCNT+1),h
	ld hl,(lr_dpairs)
	ld a,(lr_dpairs+2)
	ld (ix+V_TOFF),l
	ld (ix+V_TOFF+1),h
	ld (ix+V_TOFF+2),a
ca_chunk:
	ld a,(ix+V_PAIRCNT+1)
	or a
	jr nz,ca_big
	ld a,(ix+V_PAIRCNT)
	or a
	jr z,eg_ca_done
	cp 97
	jr c,ca_have
ca_big:
	ld a,96
ca_have:
	ld (ix+V_TMP),a
	ld l,(ix+V_PAIRCNT)
	ld h,(ix+V_PAIRCNT+1)
	ld e,a
	ld d,0
	or a
	sbc hl,de
	ld (ix+V_PAIRCNT),l
	ld (ix+V_PAIRCNT+1),h
	ld a,(ix+V_TMP)
	add a,a
	ld c,a
	ld b,0
	push bc
	call eg_toff_get
	ld de,EG_ITEM
	EG_CALL(eg_lib_read)
	pop bc
	ret nz
	call eg_toff_add
	ld a,(ix+V_TMP)
	ld b,a
	ld hl,EG_ITEM
ca_pair:
	push bc
	push hl
	ld a,(hl)
	call eg_unknown_of
	jr nz,ca_bad
	ld (ix+V_TMP+1),a
	pop hl
	inc hl
	push hl
	ld a,(hl)
	call eg_unknown_of
	jr nz,ca_bad
	ld (ix+V_TMP+2),a
	EG_PTR(EG_COND)
	ld e,(ix+V_NCOND)
	ld d,0
	add hl,de
	add hl,de
	ld a,(ix+V_TMP+1)
	ld (hl),a
	inc hl
	ld a,(ix+V_TMP+2)
	ld (hl),a
	inc (ix+V_NCOND)
	pop hl
	inc hl
	pop bc
	djnz ca_pair
	jr ca_chunk
ca_bad:
	pop hl
	pop bc
	ret
eg_ca_done:
	xor a
	ret

; in: A = a symbol id of the record. out: Z and A = the new unknown for that variable; or NZ and
; A = EG_LIBRARY when the symbol is not a variable of the statement. Destroys B, C, D, E, H, L.
eg_unknown_of:
	sub (ix+V_NCONST)
	jr c,uo_bad
	cp EG_MAX_VARS
	jr nc,uo_bad
	push af
	EG_VBIT()
	and (hl)
	jr z,uo_unset
	EG_PTR(EG_RANK)
	pop af
	ld e,a
	ld d,0
	add hl,de
	ld a,(hl)
	add a,(ix+V_BASE_ID)
	cp a
	ret
uo_unset:
	pop af
uo_bad:
	ld a,EG_LIBRARY
	or a
	ret

; Closes each goal this apply made that equals a hypothesis of the theorem, the first in the
; theorem's order. out: Z, or NZ and A = EG_TOO_LARGE.
eg_close_equal:
	ld a,(ix+V_NEWG)
	ld (ix+V_CEG),a
ce_goal:
	ld a,(ix+V_CEG)
	cp (ix+V_NGOAL)
	jr nz,ce_do
	xor a
	ret
ce_do:
	xor a
	ld (ix+V_STEP),a
ce_hyp:
	ld a,(ix+V_STEP)
	cp (ix+V_NHYP)
	jr z,ce_next
	ld (ix+V_MODE),2
	ld a,(ix+V_CEG)
	call eg_goal_ptr
	ld e,(hl)
	inc hl
	ld d,(hl)
	EG_LHL(0)
	add hl,de
	push hl
	ld a,(ix+V_STEP)
	add a,a
	push af
	EG_PTR(EG_HYPS)
	pop af
	ld e,a
	ld d,0
	add hl,de
	ld e,(hl)
	inc hl
	ld d,(hl)
	EG_LHL(0)
	add hl,de
	ex de,hl
	pop hl
	ld a,(de)
	cp $FF
	jr z,ce_full
	ld b,a
	ld a,(hl)
	cp $FF
	jr z,ce_full
	cp b
	jr z,ce_full
	call eg_visit
	jr nz,ce_fail
	jr ce_differ
ce_full:
	call eg_uni
	jr z,ce_equal
	cp EG_CONSTRUCTOR
	jr nz,ce_fail
ce_differ:
	inc (ix+V_STEP)
	jr ce_hyp
ce_equal:
	ld a,(ix+V_CEG)
	call eg_goal_ptr
	inc hl
	inc hl
	ld (hl),2
	inc hl
	ld a,(ix+V_STEP)
	ld (hl),a
	inc hl
	ld (hl),0
	dec (ix+V_NOPEN)
ce_next:
	inc (ix+V_CEG)
	jr ce_goal
ce_fail:
	or a
	ret

ea_no_session:
	ld a,EG_NO_SESSION
	jr ea_say
ea_barred:
	ld a,EG_BARRED
	jr ea_say
ea_no_goal:
	ld a,EG_NO_GOAL
	jr ea_say
ea_not_open:
	ld a,EG_NOT_OPEN
	jr ea_say
ea_not_assertion:
	ld a,EG_NOT_ASSERTION
	jr ea_say
ea_forward:
	ld a,EG_FORWARD
	jr ea_say
ea_bare_goal:
	ld a,EG_BARE
	jr ea_say
ea_cap_goals:
	ld a,EG_CAP_GOALS
	jr ea_say
ea_cap_unknowns:
	ld a,EG_CAP_UNKNOWNS
	jr ea_say
ea_cap_heap:
	ld a,EG_CAP_HEAP
	jr ea_say
ea_library:
	ld a,EG_LIBRARY
	jr ea_say
ea_cap_conds:
	ld a,EG_CAP_CONDS
ea_say:
	or a
	ret
ea_fail:
	push af
	call eg_rollback
	pop af
	or a
	ret
ea_done:
	ld a,(ix+V_SNAP)
	cp EG_SNAP_SAVED
	jr nz,ea_stepped
	inc (ix+V_SNAP)
ea_stepped:
	ld l,(ix+V_VISITS)
	ld h,(ix+V_VISITS+1)
	ld e,(ix+V_NOPEN)
	xor a
	ret

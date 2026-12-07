; eg_start and the passes over a record's trees.

; Scans every tree of the record the reader describes, from the item at V_TOFF: each is read,
; checked and its length kept in EG_LENS, until the trees and the distinct variables they hold
; come to one more than the record's hypotheses (the record's floats are exactly those variables,
; and its essential hypotheses are the rest). out: Z, V_NTREES = the trees read, V_NESS = the
; essential hypotheses, V_DCOUNT, V_OCC, V_BYTES, EG_VSET; or NZ and A = status. Destroys all
; but IX.
eg_pass:
	call ep_init
	ld a,(ix+V_TOFF)
	ld (ix+V_ITEM_OFF),a
	ld a,(ix+V_TOFF+1)
	ld (ix+V_ITEM_OFF+1),a
	ld a,(ix+V_TOFF+2)
	ld (ix+V_ITEM_OFF+2),a
ep_tree:
	call eg_head
	ret nz
ep_have:
	ld a,(ix+V_NTREES)
	cp EG_MAX_HYPS + 1
	jr nc,ep_bad
	ld (ix+V_STEP),a
	call eg_slot
	ld a,(ix+V_TLEN)
	ld (hl),a
	call eg_body
	ret nz
	ld l,(ix+V_TLEN)
	ld h,0
	ld c,l
	ld b,h
	ld e,(ix+V_BYTES)
	ld d,(ix+V_BYTES+1)
	add hl,de
	ld (ix+V_BYTES),l
	ld (ix+V_BYTES+1),h
	ld hl,EG_ITEM
	call eg_scan
	ret nz
	inc (ix+V_NTREES)
	ld a,(ix+V_NTREES)
	add a,(ix+V_DCOUNT)
	ld b,a
	ld a,(lr_dnhyps)
	inc a
	cp b
	jr z,ep_done
	jr nc,ep_tree
ep_bad:
	ld a,EG_LIBRARY
	or a
	ret
ep_done:
	ld a,(ix+V_NTREES)
	dec a
	ld (ix+V_NESS),a
	xor a
	ret

; As eg_pass for a record whose first tree's header eg_head has read, with V_ITEM_OFF set to where
; that header began.
eg_pass_headed:
	call ep_init
	jr ep_have

ep_init:
	xor a
	ld (ix+V_NTREES),a
	ld (ix+V_DCOUNT),a
	ld (ix+V_OCC),a
	ld (ix+V_OCC+1),a
	ld (ix+V_BYTES),a
	ld (ix+V_BYTES+1),a
	EG_PTR(EG_VSET)
	ld b,EG_VSET_SIZE
	xor a
ep_clear:
	ld (hl),a
	inc hl
	djnz ep_clear
	ret

; out: HL = the slot of tree V_STEP in EG_LENS: its length (1 byte), a spare byte, its heap offset
; (2 bytes). Destroys A, DE.
eg_slot:
	ld a,(ix+V_STEP)
	add a,a
	add a,a
	EG_LHL(0)
	ld de,EG_LENS
	add hl,de
	ld e,a
	ld d,0
	add hl,de
	ret

; Copies the trees eg_pass scanned to the heap from its top, in the record's order, with V_MODE,
; and leaves each tree's heap offset in its slot. out: Z, V_HEAP the new top; or NZ and A =
; status. Destroys all but IX.
eg_pass_copy:
	ld a,(ix+V_ITEM_OFF)
	ld (ix+V_TOFF),a
	ld a,(ix+V_ITEM_OFF+1)
	ld (ix+V_TOFF+1),a
	ld a,(ix+V_ITEM_OFF+2)
	ld (ix+V_TOFF+2),a
	ld (ix+V_STEP),0
epc_tree:
	call eg_slot
	ld a,(hl)
	ld (ix+V_TLEN),a
	ld (ix+V_TLEN+1),0
	inc hl
	inc hl
	ld a,(ix+V_HEAP)
	ld (hl),a
	inc hl
	ld a,(ix+V_HEAP+1)
	ld (hl),a
	ld bc,1
	call eg_toff_add
	call eg_body
	ret nz
	EG_PTR(0)
	ld e,(ix+V_HEAP)
	ld d,(ix+V_HEAP+1)
	add hl,de
	ex de,hl
	ld c,(ix+V_TLEN)
	ld b,0
	ld hl,EG_ITEM
	call eg_copy
	ex de,hl
	EG_LDE(0)
	or a
	sbc hl,de
	ld (ix+V_HEAP),l
	ld (ix+V_HEAP+1),h
	inc (ix+V_STEP)
	ld a,(ix+V_STEP)
	cp (ix+V_NTREES)
	jr nz,epc_tree
	xor a
	ret

; in: IX = the workspace, HL = the theorem's assertion number. Reads the library's counts and
; syntax arities, the theorem's trees and disjoint pairs, and starts a session: goal 0 open
; holding the conclusion, the hypotheses and pairs in their tables. out: A = status, Z when 0.
eg_start:
	ld (EG_BASE),ix
	ld (ix+V_STATE),0
	ld (ix+V_SNAP),0
	ld (ix+V_TRY),0
	ld (ix+V_FSTATE),0
	ld (ix+V_FACT),0
	ld (ix+V_FIN),0
	ld (ix+V_THEOREM),l
	ld (ix+V_THEOREM+1),h
	EG_CALL(eg_lib_assertion_count)
	ret nz
	ld de,$4001
	or a
	sbc hl,de
	jp nc,est_library
	EG_CALL(eg_lib_symbol_counts)
	ret nz
	ld (ix+V_NCONST),b
	ld a,c
	cp EG_MAX_VARS + 1
	jp nc,est_library
	EG_CALL(eg_lib_syntax_count)
	jr z,est_counted
	cp 9
	ret nz
	jp est_library
est_counted:
	ld a,h
	or a
	jp nz,est_library
	ld a,l
	cp EG_MAX_SYNTAX + 1
	jp nc,est_library
	ld (ix+V_NSYN),a
	EG_PTR(EG_ARITY)
	ex de,hl
	ld bc,EG_ARITY_SIZE
	EG_CALL(eg_lib_arities)
	ret nz
	ld l,(ix+V_THEOREM)
	ld h,(ix+V_THEOREM+1)
	EG_CALL(eg_lib_record)
	ret nz
	ld a,(lr_dkind)
	cp 1
	jp nz,est_theorem
	ld a,(lr_dnpairs+1)
	or a
	jp nz,est_theorem
	ld a,(lr_dnpairs)
	cp EG_MAX_PAIRS + 1
	jp nc,est_theorem
	ld (ix+V_NPAIR),a
	EG_TYPECODE(est_library)
	cp (ix+V_NCONST)
	jp nc,est_library
	ld (ix+V_PROV),a
	ld l,(ix+V_THEOREM)
	ld h,(ix+V_THEOREM+1)
	call eg_item_row
	ret nz
	call eg_pass
	jr z,est_scanned
	cp EG_NOT_ASSERTION
	ret nz
	jp est_theorem
est_scanned:
	ld l,(ix+V_BYTES)
	ld h,(ix+V_BYTES+1)
	ld de,EG_MAX_HEAP + 1
	or a
	sbc hl,de
	jr c,est_fits
	ld a,EG_CAP_HEAP
	or a
	ret
est_fits:
	ld (ix+V_RINDEX),0
	ld hl,EG_HEAP
	ld (ix+V_HEAP),l
	ld (ix+V_HEAP+1),h
	xor a
	ld (ix+V_NUNK),a
	ld (ix+V_NGOAL),a
	ld (ix+V_NCOND),a
	ld (ix+V_TRAIL),a
	ld (ix+V_MODE),a
	EG_PTR(EG_DONE)
	ld d,h
	ld e,l
	inc de
	ld (hl),a
	ld bc,EG_DONE_SIZE - 1
	ldir
	call eg_pass_copy
	ret nz
	ld (ix+V_STEP),0
	ld a,(ix+V_NESS)
	or a
	jr z,est_hyps_done
est_hyp:
	call eg_slot
	inc hl
	inc hl
	ld c,(hl)
	inc hl
	ld b,(hl)
	push bc
	EG_PTR(EG_HYPS)
	ld a,(ix+V_STEP)
	add a,a
	ld e,a
	ld d,0
	add hl,de
	pop bc
	ld (hl),c
	inc hl
	ld (hl),b
	inc (ix+V_STEP)
	ld a,(ix+V_STEP)
	cp (ix+V_NESS)
	jr nz,est_hyp
est_hyps_done:
	ld a,(ix+V_NESS)
	ld (ix+V_NHYP),a
	call eg_slot
	inc hl
	inc hl
	ld c,(hl)
	inc hl
	ld b,(hl)
	push bc
	EG_PTR(EG_GOALS)
	pop bc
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
	ld a,(ix+V_NPAIR)
	or a
	jr z,est_live
	add a,a
	ld c,a
	ld b,0
	ld hl,(lr_dpairs)
	ld a,(lr_dpairs+2)
	ld de,EG_ITEM
	EG_CALL(eg_lib_read)
	ret nz
	EG_PTR(EG_PAIRS)
	ex de,hl
	ld hl,EG_ITEM
	ld a,(ix+V_NPAIR)
	add a,a
	ld b,a
est_pair:
	ld a,(hl)
	inc hl
	call eg_var_index
	jp c,est_library
	ld (de),a
	inc de
	djnz est_pair
est_live:
	ld a,1
	ld (ix+V_NGOAL),a
	ld (ix+V_NOPEN),a
	ld (ix+V_STATE),EG_LIVE
	xor a
	ret
; in: A = a symbol id. out: A = the variable's index, or carry when the symbol is not a variable.
eg_var_index:
	sub (ix+V_NCONST)
	ret c
	cp EG_MAX_VARS
	ccf
	ret

est_library:
	ld a,EG_LIBRARY
	or a
	ret
est_theorem:
	ld a,EG_THEOREM
	or a
	ret

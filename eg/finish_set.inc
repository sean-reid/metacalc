; The helpers of eg_finish: the unknowns and the leaves that bind them, the next variable to try, the
; copy of EG_DONE, and the setup that reads the library.

; in: A = an unknown's id. out: HL = its entry. Destroys DE.
fin_unk_ptr:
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
	ret

; in: A = an unknown's id. out: HL = its entry; Z and A = the variable's index when a leaf of
; EG_LENS is its binding, else NZ. Destroys DE.
fin_leaf_of:
	call fin_unk_ptr
	push hl
	ld e,(hl)
	inc hl
	ld d,(hl)
	ld hl,-EG_LENS
	add hl,de
	pop de
	jr nc,fl_no
	ld a,h
	or a
	jr nz,fl_no
	ld a,l
	cp EG_MAX_VARS
	jr nc,fl_no
	ex de,hl
	cp a
	ret
fl_no:
	ex de,hl
	or 1
	ret

; in: A = a first id. out: Z and A = the first unbound unknown at or above it, or NZ. Destroys C,
; DE, HL.
fin_unbound_from:
	ld c,a
fu_loop:
	ld a,c
	cp (ix+V_NUNK)
	jr nc,fu_none
	call fin_unk_ptr
	ld a,(hl)
	inc hl
	or (hl)
	jr z,fu_found
	inc c
	jr fu_loop
fu_found:
	ld a,c
	ret
fu_none:
	or 1
	ret

; in: A = an unknown's id. out: Z with C = the highest unknown below it that a leaf binds and A
; = that leaf's variable, or NZ.
fin_prev_bound:
	ld c,a
fpb_loop:
	ld a,c
	or a
	jr z,fpb_none
	dec c
	ld a,c
	call fin_leaf_of
	jr nz,fpb_loop
	ret
fpb_none:
	or 1
	ret

; Unbinds every unknown a leaf binds.
fin_unbind_all:
	ld c,0
fua_loop:
	ld a,c
	cp (ix+V_NUNK)
	ret nc
	call fin_leaf_of
	jr nz,fua_next
	call fin_zero2
fua_next:
	inc c
	jr fua_loop

; Unbinds the unknown V_FUNK.
fin_unbind_funk:
	ld a,(ix+V_FUNK)
	call fin_unk_ptr

; Zeroes the word at HL. Destroys A, HL.
fin_zero2:
	xor a
	ld (hl),a
	inc hl
	ld (hl),a
	ret

; The next variable for the unknown V_FUNK from V_FNEXT, advancing it. out: Z and C = the variable's
; index, or NZ when the two passes are done. The first pass takes the theorem's own variables of
; the unknown's typecode, the second the others.
fin_next_cand:
	ld a,(ix+V_FUNK)
	call fin_unk_ptr
	inc hl
	inc hl
	ld e,(hl)
	ld d,0
	push de
	EG_PTR(FIN_TC)
	pop de
	add hl,de
	ld b,(hl)
fc_loop:
	ld a,(ix+V_FNEXT)
	and $7F
	ld c,a
	EG_PTR(FIN_TC)
	ld e,c
	ld d,0
	add hl,de
fc_scan:
	ld a,c
	cp (ix+V_FNV)
	jr nc,fc_end
	ld a,(hl)
	inc hl
	inc c
	cp b
	jr nz,fc_scan
	ld a,(ix+V_FNEXT)
	and $80
	or c
	ld (ix+V_FNEXT),a
	dec c
	push bc
	ld a,c
	EG_PTR(FIN_OWN)
	call eg_setpos
	and (hl)
	pop bc
	jr z,fc_foreign
	bit 7,(ix+V_FNEXT)
	jr nz,fc_loop
	xor a
	ret
fc_foreign:
	bit 7,(ix+V_FNEXT)
	jr z,fc_loop
	xor a
	ret
fc_end:
	bit 7,(ix+V_FNEXT)
	jr nz,fc_none
	ld (ix+V_FNEXT),$80
	jr fc_loop
fc_none:
	or 1
	ret

fin_save_done:
	EG_PTR(EG_DONE)
	push hl
	EG_PTR(FIN_DONE)
	jr fd_copy

fin_restore_done:
	EG_PTR(FIN_DONE)
	push hl
	EG_PTR(EG_DONE)
fd_copy:
	ex de,hl
	pop hl
	ld bc,EG_DONE_SIZE
	ldir
	ret

; The typecode of each library variable, the theorem's own variables as a set, and the leaves.
; out: Z, or NZ and A = status.
fin_tables:
	EG_PTR(FIN_TC)
	ex de,hl
	ld bc,EG_MAX_VARS
	EG_CALL(eg_lib_typecodes)
	ret nz
	ld (ix+V_FNV),b
	EG_PTR(FIN_OWN)
	push hl
	ld b,16
	xor a
fo_clear:
	ld (hl),a
	inc hl
	djnz fo_clear
	pop hl
	ld (ix+V_SETP),l
	ld (ix+V_SETP+1),h
	EG_PTR(EG_GOALS)
	ld e,(hl)
	inc hl
	ld d,(hl)
	call fin_walk
	ret nz
	ld (ix+V_FNEXT),0
fo_hyp:
	ld a,(ix+V_FNEXT)
	cp (ix+V_NHYP)
	jr nc,fo_leaves
	add a,a
	ld c,a
	EG_PTR(EG_HYPS)
	ld b,0
	add hl,bc
	ld e,(hl)
	inc hl
	ld d,(hl)
	call fin_walk
	ret nz
	inc (ix+V_FNEXT)
	jr fo_hyp
fo_leaves:
	EG_PTR(EG_LENS)
	ld b,EG_MAX_VARS
	ld a,$80
fo_leaf:
	ld (hl),a
	inc hl
	inc a
	djnz fo_leaf
	xor a
	ret

; in: DE = a term's offset. Sets the variable bits of the term in the set at V_SETP. out: Z, or NZ
; and A = status.
fin_walk:
	EG_LHL(0)
	add hl,de
	push hl
	call fin_fresh
	pop hl
	ld (ix+V_WMODE),2
	call eg_walk
	or a
	ret

; Reads the theorem's second list of distinct variable pairs, the ones that involve a dummy variable,
; into the first bytes of EG_RANK, the lower variable first, and its length into V_FDUM. out: Z, or
; NZ and A = status; EG_TOO_LARGE for more than EG_MAX_DUMMY pairs.
fin_pairs:
	ld l,(ix+V_THEOREM)
	ld h,(ix+V_THEOREM+1)
	EG_CALL(eg_lib_record)
	ret nz
	ld a,(lr_dclen)
	ld e,a
	ld d,0
	ld hl,(lr_dconc)
	add hl,de
	ld a,(lr_dconc+2)
	adc a,0
	ld (ix+V_TMP),l
	ld (ix+V_TMP+1),h
	ld (ix+V_TMP+2),a
	ld bc,2
	ld de,EG_ITEM
	EG_CALL(eg_lib_read)
	ret nz
	ld hl,(EG_ITEM)
	ld a,h
	or a
	jr nz,fp_big
	ld a,l
	cp EG_MAX_DUMMY + 1
	jr nc,fp_big
	ld (ix+V_FDUM),a
	or a
	ret z
	add a,a
	ld c,a
	ld b,0
	ld l,(ix+V_TMP)
	ld h,(ix+V_TMP+1)
	ld de,2
	add hl,de
	ld a,(ix+V_TMP+2)
	adc a,0
	ld de,EG_ITEM
	EG_CALL(eg_lib_read)
	ret nz
	EG_PTR(EG_RANK)
	ld de,EG_ITEM
	ld b,(ix+V_FDUM)
fp_pair:
	ld a,(de)
	inc de
	call eg_var_index
	jp c,est_library
	ld c,a
	ld a,(de)
	inc de
	call eg_var_index
	jp c,est_library
	cp c
	jr c,fp_swap
	ld (hl),c
	inc hl
	ld (hl),a
	jr fp_next
fp_swap:
	ld (hl),a
	inc hl
	ld (hl),c
fp_next:
	inc hl
	djnz fp_pair
	xor a
	ret
fp_big:
	ld a,EG_TOO_LARGE
	or a
	ret

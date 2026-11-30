; The statement of an assertion applied to the entries on the stack, built on the scratch: its stored
; conclusion tree with each variable replaced by the tree of the float's entry, its conclusion's
; symbols likewise. An entry is, at its address: the address of the entry below it (2), its tree's
; bytes (2), its nodes (2), its tokens (2), the tree's bytes, the tokens a byte each after the
; typecode. A float's entry is found by the variable's number, the symbol's id less the constants',
; in a table of 3 bytes a float below the frames: that number, the entry's address.

; in: pt_j, pt_want, pt_kind, pt_final. A syntax step pops the hypotheses of the assertion and
; pushes its statement. The goal's own step builds it and ends the call.
pg_apply:
	call pg_rec
	ld a,(pt_final)
	or a
	jr nz,pga_pop
	ld a,(pt_tc)
	ld hl,pv_tc
	cp (hl)
	jp z,pg_bad_goalarg
pga_pop:
	call pg_pop
	call pg_tree
	jp pg_build

; in: pt_j. out: HL = the address of the assertion's first hypothesis, A = its hypothesis count, the
; record's page in bank B and pv_lim its end. Leaves with the reader's status for a pointer off the
; page or the library.
pg_open:
	ld hl,(pt_j)
	xor a
	add hl,hl
	rla
	add hl,hl
	rla
	ld bc,(pv_dir)
	add hl,bc
	ld c,a
	ld a,(pv_dir+2)
	adc a,c
	call pw_map
	jp nz,pw_leave
	ld (pv_lim),de
	ld bc,4
	call pw_room
	jp nz,pw_leave
	ld e,(hl)
	inc hl
	ld d,(hl)
	inc hl
	ld b,(hl)
	inc hl
	ld a,(hl)
	or a
	jp nz,pg_bad_lib
	ex de,hl
	ld a,b
	call pw_map
	jp nz,pw_leave
	ld (pv_lim),de
	ld bc,2
	call pw_room
	jp nz,pw_leave
	inc hl
	ld c,(hl)
	inc hl
	ld b,0
	add hl,bc
	jp c,pg_bad_lib
	ld bc,1
	call pw_room
	jp nz,pw_leave
	ld a,(hl)
	inc hl
	ret

; Reads the record of assertion pt_j: pt_nh, pt_nf, the table of floats, pt_tc, pt_cp, pt_cl (the
; conclusion's symbols after its typecode, or those of hypothesis pt_want), pt_rpg (its page).
pg_rec:
	ld hl,(pg_fp)
	ld (pt_tt),hl
	call pg_open
	ld (pt_nh),a
	ld (pr_cnt),a
	xor a
	ld (pt_nf),a
	ld (pr_idx),a
pgr_next:
	ld a,(pr_cnt)
	or a
	jr z,pgr_pairs
	dec a
	ld (pr_cnt),a
	ld bc,2
	call pw_room
	jp nz,pw_leave
	ld a,(hl)
	or a
	jr z,pgr_float
	cp 1
	jp nz,pg_bad_lib
	inc hl
	ld c,(hl)
	inc hl
	ld b,0
	ld a,(pr_idx)
	ld d,a
	ld a,(pt_want)
	cp d
	jr nz,pgr_far
	ld (pt_cp),hl
	ld a,c
	ld (pt_cl),a
pgr_far:
	add hl,bc
	jp c,pg_bad_lib
	jr pgr_step
pgr_float:
	inc hl
	ld c,(hl)
	inc hl
	ld a,(pt_nf)
	inc a
	ld (pt_nf),a
	ld a,(pt_kind)
	or a
	jr nz,pgr_step
	push hl
	ld hl,(pt_tt)
	dec hl
	dec hl
	dec hl
	ld de,(pg_hp)
	push hl
	or a
	sbc hl,de
	pop hl
	jp c,pg_scratch
	ld (pt_tt),hl
	ld a,(pt_nc)
	ld b,a
	ld a,c
	sub b
	ld (hl),a
	pop hl
pgr_step:
	ld a,(pr_idx)
	inc a
	ld (pr_idx),a
	jr pgr_next
pgr_pairs:
	ld bc,2
	call pw_room
	jp nz,pw_leave
	ld e,(hl)
	inc hl
	ld d,(hl)
	inc hl
	ex de,hl
	add hl,hl
	jp c,pg_bad_lib
	add hl,de
	jp c,pg_bad_lib
	ld bc,2
	call pw_room
	jp nz,pw_leave
	ld a,(hl)
	or a
	jp z,pg_bad_lib
	ld c,a
	ld b,0
	inc bc
	call pw_room
	jp nz,pw_leave
	inc hl
	ld a,(pt_want)
	ld d,a
	ld a,(pt_nh)
	cp d
	jr z,pgr_conc
	jr nc,pgr_have
pgr_conc:
	ld (pt_cp),hl
	dec c
	ld a,c
	ld (pt_cl),a
pgr_have:
	ld hl,(pt_cp)
	ld a,(hl)
	ld (pt_tc),a
	inc hl
	ld (pt_cp),hl
	ld a,(pt_cl)
	or a
	jp z,pg_bad_lib
	dec a
	ld (pt_cl),a
	in a,(7)
	ld (pt_rpg),a
	ret

; in: HL = an entry's address. out: carry when it lies above the run's base entry. Destroys A.
pg_above:
	ld a,(pg_rb+1)
	cp h
	ret nz
	ld a,(pg_rb)
	cp l
	ret

; Takes the entries the step uses off the stack: all the assertion's hypotheses for a syntax step,
; its floats for the goal. Fills the table with the floats' entries, pt_s = where the new entry goes
; (the lowest entry taken, else the free end), pt_prev = the entry below. The goal's step leaves
; nothing under the floats.
pg_pop:
	ld hl,(pg_hp)
	ld (pt_s),hl
	ld hl,(pg_top)
	ld a,(pt_kind)
	or a
	jr nz,pgp_done
	ld a,(pt_nf)
	ld b,a
	ld a,(pt_final)
	or a
	ld a,(pt_nh)
	jr z,pgp_count
	ld a,b
pgp_count:
	sub b
	ld c,a
	jr z,pgp_floats
pgp_ess:
	call pg_above
	jp nc,pg_empty
	ld (pt_s),hl
	ld a,(hl)
	inc hl
	ld h,(hl)
	ld l,a
	dec c
	jr nz,pgp_ess
pgp_floats:
	ld a,b
	or a
	jr z,pgp_done
	ld de,(pt_tt)
	inc de
pgp_flt:
	call pg_above
	jp nc,pg_empty
	ld (pt_s),hl
	ld a,l
	ld (de),a
	inc de
	ld a,h
	ld (de),a
	inc de
	inc de
	ld a,(hl)
	inc hl
	ld h,(hl)
	ld l,a
	djnz pgp_flt
pgp_done:
	ld (pt_prev),hl
	ld a,(pt_final)
	or a
	ret z
	ld a,(pt_kind)
	or a
	ret nz
	ld a,h
	or l
	jp nz,pg_bad_floats
	ret

; out: pt_tpg, pt_tp, pt_tl: the page, address and length of the stored tree of the record's
; conclusion, or of the essential hypothesis pt_skip, as the trees section lays them out: after the
; syntax table's rows, one 4 byte offset an assertion, and there for each essential hypothesis then
; the conclusion a length (FEh none, FFh and two bytes, else one) and the nodes.
pg_tree:
	ld a,(pt_trees)
	or a
	jp z,pg_bad_notree
	ld hl,(pt_trn)
	ld d,h
	ld e,l
	add hl,hl
	add hl,de
	inc hl
	inc hl
	ld bc,(pt_tro)
	add hl,bc
	ld a,(pt_tro+2)
	adc a,0
	ld b,a
	push hl
	ld hl,(pt_j)
	xor a
	add hl,hl
	rla
	add hl,hl
	rla
	ld c,a
	ex de,hl
	pop hl
	add hl,de
	ld a,b
	adc a,c
	call pw_map
	jp nz,pw_leave
	ld (pv_lim),de
	ld bc,4
	call pw_room
	jp nz,pw_leave
	ld e,(hl)
	inc hl
	ld d,(hl)
	inc hl
	ld b,(hl)
	inc hl
	ld a,(hl)
	or a
	jp nz,pg_bad_lib
	ex de,hl
	ld a,b
	call pw_map
	jp nz,pw_leave
	ld (pv_lim),de
	ld a,(pt_skip)
	cp $FF
	jr nz,pgt_count
	ld a,(pt_nf)
	ld b,a
	ld a,(pt_nh)
	sub b
pgt_count:
	ld (pr_cnt),a
pgt_skip:
	ld a,(pr_cnt)
	or a
	jr z,pgt_want
	dec a
	ld (pr_cnt),a
	call pgt_hdr
	add hl,bc
	jp c,pg_bad_lib
	jr pgt_skip
pgt_want:
	call pgt_hdr
	ld a,b
	or c
	jp z,pg_bad_notree
	call pw_room
	jp nz,pw_leave
	ld (pt_tp),hl
	ld (pt_tl),bc
	in a,(7)
	ld (pt_tpg),a
	ret

; in: HL = a tree's header. out: HL past it, BC = the tree's length, 0 for no tree. Leaves with
; the reader's status for a header past the page.
pgt_hdr:
	ld bc,1
	call pw_room
	jp nz,pw_leave
	ld a,(hl)
	inc hl
	cp $FE
	jr z,pgh_none
	cp $FF
	jr z,pgh_long
	ld c,a
	ld b,0
	ret
pgh_none:
	ld bc,0
	ret
pgh_long:
	ld bc,2
	call pw_room
	jp nz,pw_leave
	ld c,(hl)
	inc hl
	ld b,(hl)
	inc hl
	ret

; in: C = a variable's number. out: HL = the address of the entry of the float with that number.
; Destroys A, B.
pg_slot:
	ld hl,(pt_tt)
	ld a,(pt_nf)
	ld b,a
	or a
	jp z,pg_bad_var
pgs_loop:
	ld a,(hl)
	cp c
	jr z,pgs_hit
	inc hl
	inc hl
	inc hl
	djnz pgs_loop
	jp pg_bad_var
pgs_hit:
	inc hl
	ld a,(hl)
	inc hl
	ld h,(hl)
	ld l,a
	ret

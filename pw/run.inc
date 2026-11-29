; The pass over a goal's float arguments: the steps of the run in hand, the entries a step makes, the
; saved steps built again under a frame, and the stubs every refusal leaves by.

; The steps of the run in hand, one unit each, until pp reaches its end.
pg_loop:
	ld hl,(pg_pp)
	ld de,(pg_end)
	or a
	sbc hl,de
	jp z,pg_runend
	jp nc,pg_bad_step
	call pg_unit
	ld a,(pv_rpage)
	out (7),a
	ld hl,(pg_pp)
	ld a,(hl)
	inc hl
	cp $FF
	jr nz,pgl_num
	ld (pg_pp),hl
	jr pg_loop
pgl_num:
	cp $F0
	jr c,pgl_small
	sub $F0
	ld b,a
	ld de,(pg_end)
	push hl
	or a
	sbc hl,de
	pop hl
	jp nc,pg_bad_step
	ld c,(hl)
	inc hl
	ld (pg_pp),hl
	ld hl,$F0
	add hl,bc
	ex de,hl
	jr pgl_n
pgl_small:
	ld (pg_pp),hl
	ld e,a
	ld d,0
pgl_n:
	ld a,(pv_nhyps)
	ld c,a
	ld b,0
	ld h,d
	ld l,e
	or a
	sbc hl,bc
	jr c,pgl_hyp
	ld bc,(pv_nrefs)
	ld d,h
	ld e,l
	or a
	sbc hl,bc
	jr c,pgl_ref
	jp pgl_saved

; A float of the theorem: DE = its number.
pgl_hyp:
	ld hl,PW_HYPK
	add hl,de
	ld a,(hl)
	or a
	jp nz,pg_bad_goalarg
	push de
	ld hl,(pv_id)
	ld (pt_j),hl
	call pg_open
	pop de
	ld a,e
	or a
	jr z,pgh_there
pgh_skip:
	ld a,(hl)
	inc hl
	or a
	jr z,pgh_float
	ld c,(hl)
	inc hl
	ld b,0
	add hl,bc
	jr pgh_next
pgh_float:
	inc hl
pgh_next:
	dec e
	jr nz,pgh_skip
pgh_there:
	ld bc,2
	call pw_room
	jp nz,pw_leave
	ld a,(hl)
	or a
	jp nz,pg_bad_goalarg
	inc hl
	ld a,(hl)
	jr pg_leaf

; A reference: DE = its place in the list.
pgl_ref:
	ld hl,(pv_refs)
	add hl,de
	add hl,de
	ld e,(hl)
	inc hl
	ld d,(hl)
	bit 7,d
	jr nz,pgr_dummy
	ld (pt_j),de
	xor a
	ld (pt_final),a
	jp pg_apply
pgr_dummy:
	ld a,e

; in: A = a variable's symbol id. Pushes the entry of that variable alone: one node, one token.
pg_leaf:
	ld c,a
	ld a,(pt_nc)
	ld b,a
	ld a,c
	sub b
	jp c,pg_bad_var
	ld b,a
	cp 127
	ld a,10
	jr c,pgf_room
	inc a
pgf_room:
	ld c,a
	ld hl,(pg_fp)
	ld de,(pg_hp)
	or a
	sbc hl,de
	ld a,h
	or a
	jr nz,pgf_fits
	ld a,l
	cp c
	jp c,pg_scratch
pgf_fits:
	ex de,hl
	ld de,(pg_top)
	ld (hl),e
	inc hl
	ld (hl),d
	inc hl
	ld a,c
	sub 9
	ld (hl),a
	inc hl
	ld (hl),0
	inc hl
	ld (hl),1
	inc hl
	ld (hl),0
	inc hl
	ld (hl),1
	inc hl
	ld (hl),0
	inc hl
	ld a,b
	cp 127
	jr nc,pgf_two
	add a,$80
	ld (hl),a
	inc hl
	jr pgf_tok
pgf_two:
	ld (hl),$FF
	inc hl
	sub 127
	ld (hl),a
	inc hl
pgf_tok:
	ld a,(pt_nc)
	add a,b
	ld (hl),a
	inc hl
	ex de,hl
	ld hl,(pg_hp)
	ld (pg_top),hl
	ld (pg_hp),de
	jp pg_loop

; A saved step used again: HL = its place among the markers. The run in hand goes under a frame
; of 6 bytes at the end of the scratch, and the entry's steps run from its first to its marker.
pgl_saved:
	ld de,(pv_nsaved)
	push hl
	or a
	sbc hl,de
	pop hl
	jp nc,pg_bad_savedno
	add hl,hl
	add hl,hl
	ld de,PW_SAVEB
	add hl,de
	ld c,(hl)
	inc hl
	ld b,(hl)
	inc hl
	ld e,(hl)
	inc hl
	ld d,(hl)
	push bc
	push de
	ld hl,(pg_fp)
	ld de,6
	or a
	sbc hl,de
	ld de,(pg_hp)
	push hl
	or a
	sbc hl,de
	pop hl
	jp c,pg_scratch
	ld (pg_fp),hl
	ld de,(pg_pp)
	ld (hl),e
	inc hl
	ld (hl),d
	inc hl
	ld de,(pg_end)
	ld (hl),e
	inc hl
	ld (hl),d
	inc hl
	ld de,(pg_rb)
	ld (hl),e
	inc hl
	ld (hl),d
	pop de
	pop bc
	ld (pg_pp),bc
	ld (pg_end),de
	ld hl,(pg_top)
	ld (pg_rb),hl
	call pg_chkrun
	jp pg_loop

; pp has reached the end of the run. A nested run must have left exactly one entry above the one
; it started on: it stays and the frame goes. The top level's end is the goal's.
pg_runend:
	ld hl,(pg_fp)
	ld de,PG_SCRATCH_END
	or a
	sbc hl,de
	jr z,pg_final
	ld hl,(pg_top)
	ld de,(pg_rb)
	or a
	sbc hl,de
	jp z,pg_bad_savedone
	ld hl,(pg_top)
	ld e,(hl)
	inc hl
	ld d,(hl)
	ld hl,(pg_rb)
	or a
	sbc hl,de
	jp nz,pg_bad_savedone
	ld hl,(pg_fp)
	ld e,(hl)
	inc hl
	ld d,(hl)
	inc hl
	ld (pg_pp),de
	ld e,(hl)
	inc hl
	ld d,(hl)
	inc hl
	ld (pg_end),de
	ld e,(hl)
	inc hl
	ld d,(hl)
	inc hl
	ld (pg_rb),de
	ld (pg_fp),hl
	jp pg_loop
pg_final:
	ld a,(pg_g)
	call pg_info
	ld a,1
	ld (pt_final),a
	jp pg_apply

pg_scratch:
	ld a,PW_ERR_SCRATCH
	jp pw_leave
pg_bad_lib:
	ld a,LIB_ERR_BAD
	jp pw_leave
pg_bad_notree:
	ld a,PW_ERR_NOTREE
	jp pw_leave
pg_bad_tree:
	ld a,PW_ERR_TREE
	jp pw_leave
pg_bad_var:
	ld a,PW_ERR_VAR
	jp pw_leave
pg_empty:
	ld a,PW_ERR_EMPTY
	jp pw_leave
pg_bad_step:
	ld a,PW_ERR_STEP
	jp pw_leave
pg_bad_savedno:
	ld a,PW_ERR_SAVEDNO
	jp pw_leave
pg_bad_savedone:
	ld a,PW_ERR_SAVEDONE
	jp pw_leave
pg_bad_goalarg:
	ld a,PW_ERR_GOALARG
	jp pw_leave
pg_bad_floats:
	ld a,PW_ERR_FLOATS
	jp pw_leave

; pw_goal and pw_goal_more: the entries, the checks before the session, and the pass over a goal's
; float arguments. Inside the session, on the private stack, with the spare page in bank C.

pw_goal:
	ld (lr_k),a
	ld a,PW_MODE_GOAL
	jr pgl_enter
pw_goal_more:
	ld a,PW_MODE_GOAL_MORE
pgl_enter:
	ld (lr_cn),a
	ld (lr_scratch),bc
	ld (lr_bufp),de
	call lr_need
	ret nz
	ld de,(lr_bufp)
	ld bc,PW_GOAL_BLOCK
	call lr_chkbuf
	ret nz
	ld a,(lr_cn)
	ld e,a
	call pw_iff

; in: B = the interrupt flag, E = the mode, interrupts off. As pw_peek, with the checks of fm's
; side in the same window, and a goal mode for the session.
pg_peek:
	in a,(7)
	push af
	in a,(5)
	ld c,a
	ld a,KERNEL_RAM_PAGE
pgk_window:
	out (5),a
	ld hl,(kv_ready)
	ld a,l
	cp PW_NEED_READY & $FF
	jr nz,pgk_bad
	ld a,h
	cp PW_NEED_READY >> 8
	jr nz,pgk_bad
	ld hl,(fv_open)
	ld a,l
	cp PW_NEED_OPEN & $FF
	jr nz,pgk_bad
	ld a,h
	cp PW_NEED_OPEN >> 8
	jr nz,pgk_bad
	ld a,(fv_walk)
	or a
	jr z,pgk_bad
	ld a,(pv_mark)
	cp PW_MARK_DONE
	jr nz,pgk_bad
	ld hl,PW_PERSIST_END - 1
	ld d,0
	xor a
pgk_sum:
	add a,(hl)
	jr nc,pgk_add
	inc d
pgk_add:
	dec l
	jr nz,pgk_sum
	ld hl,(pv_sum)
	cp l
	jr nz,pgk_bad
	ld a,d
	cp h
	jr nz,pgk_bad
	ld d,0
	jr pgk_back
pgk_bad:
	ld d,1
pgk_back:
	ld a,c
	out (5),a
pgk_window_end:
	pop hl
	ld a,d
	ld d,h
	or a
	jp z,pws_have
	ld a,PW_ERR_NO_TABLE
	jp pwk_say

; The session's body: A = 1 for a start, 2 for a continue. The reader's state is in bank B still.
pg_run:
	ld c,a
	ld a,2
	ld (pv_mode),a
	ld hl,(ls_tr)
	ld (pt_tro),hl
	ld a,(ls_tr+2)
	ld (pt_tro+2),a
	ld hl,(ls_tr_n)
	ld (pt_trn),hl
	ld a,(lr_consts)
	ld (pt_nc),a
	ld a,(ls_have)
	and LS_TREES
	ld (pt_trees),a
	ld a,c
	dec a
	jr z,pg_start
	call pg_total
	ld hl,pg_sum
	cp (hl)
	jr nz,pgr_none
	ld a,(pg_mark)
	cp PW_GOAL_SEAL
	jr nz,pgr_none
	ld hl,(fv_tokp)
	ld de,(pg_base)
	or a
	sbc hl,de
	jr nz,pgr_none
	ld a,(fv_nw)
	ld hl,pg_nw
	cp (hl)
	jr z,pg_resume
pgr_none:
	ld a,PW_ERR_NO_TABLE
	jp pw_leave
pg_resume:
	xor a
	ld (pg_mark),a
	jp pg_go

; out: A = the sum of the kept bytes after the sum. Destroys B, HL.
pg_total:
	ld hl,pg_g
	ld b,PG_KEPT_SIZE
	xor a
pgs_add:
	add a,(hl)
	inc hl
	djnz pgs_add
	ret

pg_start:
	xor a
	ld (pg_mark),a
	ld a,(lr_k)
	ld hl,pv_goals
	cp (hl)
	jr c,pgs_goal
	ld a,PW_ERR_GOAL
	jp pw_leave
pgs_goal:
	ld (pg_g),a
	ld hl,(fv_tokp)
	ld de,FM_TOKENS
	or a
	sbc hl,de
	jp c,pg_scratch
	add hl,de
	ld de,PG_SCRATCH_END
	or a
	sbc hl,de
	jp nc,pg_scratch
	add hl,de
	ld (pg_base),hl
	ld (pg_hp),hl
	ld a,(fv_nw)
	ld (pg_nw),a
	ld hl,0
	ld (pg_top),hl
	ld (pg_rb),hl
	ld hl,PG_SCRATCH_END
	ld (pg_fp),hl
	ld a,(pg_g)
	ld l,a
	ld h,0
	add hl,hl
	ld d,h
	ld e,l
	ld hl,PW_BEGIN
	add hl,de
	ld c,(hl)
	inc hl
	ld b,(hl)
	ld (pg_pp),bc
	ld hl,PW_FEND
	add hl,de
	ld c,(hl)
	inc hl
	ld b,(hl)
	ld (pg_end),bc
	ld a,(pg_g)
	call pg_info
	ld a,(pt_kind)
	or a
	jr nz,pg_go
	call pg_chkrun

pg_go:
	ld a,(pg_g)
	call pg_info
	ld a,(pt_kind)
	or a
	jp z,pg_loop
	call pg_unit
	ld a,1
	ld (pt_final),a
	jp pg_apply

; in: pg_pp and pg_end. Leaves with PW_ERR_STEP unless the proof's first byte <= pp <= end <= the
; proof's end.
pg_chkrun:
	ld hl,(pg_pp)
	ld de,(pv_proof)
	or a
	sbc hl,de
	jp c,pg_bad_step
	ld hl,(pg_end)
	ld de,(pg_pp)
	or a
	sbc hl,de
	jp c,pg_bad_step
	ld hl,(pv_pend)
	ld de,(pg_end)
	or a
	sbc hl,de
	jp c,pg_bad_step
	ret

; in: DE = an address. Leaves with PW_ERR_STEP unless the proof's first byte <= DE < the proof's end.
; Destroys HL, A.
pg_inside:
	ld hl,(pv_pend)
	or a
	sbc hl,de
	jp z,pg_bad_step
	jp c,pg_bad_step
	ld hl,(pv_proof)
	or a
	sbc hl,de
	ret c
	ret z
	jp pg_bad_step

; in: A = a goal's number. out: pt_kind (0 built by replacement, 1 a hypothesis of the theorem, 2
; the root), pt_j (the assertion whose conclusion it is built from, the theorem for 1 and 2), pt_want
; (the hypothesis's number among all of them for 1, else FFh), pt_skip (the essential hypothesis's
; number for 1, else FFh). Maps the proof's page.
pg_info:
	ld l,a
	ld h,0
	add hl,hl
	ld de,PW_STEP
	add hl,de
	ld e,(hl)
	inc hl
	ld d,(hl)
	call pg_inside
	ld a,(pv_rpage)
	out (7),a
	ld a,(de)
	inc de
	cp $F0
	jr c,pgi_small
	sub $F0
	ld b,a
	call pg_inside
	ld h,b
	ld a,(de)
	ld l,a
	ld de,$F0
	add hl,de
	jr pgi_n
pgi_small:
	ld l,a
	ld h,0
pgi_n:
	ld a,(pv_nhyps)
	ld c,a
	ld b,0
	or a
	sbc hl,bc
	jr nc,pgi_ref
	add hl,bc
	ld a,l
	ld (pt_want),a
	ld de,PW_HYPK
	add hl,de
	ld a,(hl)
	or a
	jp z,pg_bad_step
	dec a
	ld (pt_skip),a
	ld a,1
	ld (pt_kind),a
	ld hl,(pv_id)
	ld (pt_j),hl
	ret
pgi_ref:
	ld a,$FF
	ld (pt_want),a
	ld (pt_skip),a
	ld a,(pg_g)
	inc a
	ld b,a
	ld a,(pv_goals)
	cp b
	jr nz,pgi_applied
	ld a,2
	ld (pt_kind),a
	ld hl,(pv_id)
	ld (pt_j),hl
	ret
pgi_applied:
	xor a
	ld (pt_kind),a
	ld bc,(pv_nrefs)
	push hl
	or a
	sbc hl,bc
	pop hl
	jp nc,pg_bad_step
	ld de,(pv_refs)
	add hl,hl
	add hl,de
	ld e,(hl)
	inc hl
	ld d,(hl)
	bit 7,d
	jp nz,pg_bad_step
	ld (pt_j),de
	ret

; The top of every unit: returns when the slice has a unit left, else seals the build and ends the
; call with PW_ST_MORE.
pg_unit:
	ld a,(pv_cut)
	or a
	ret z
	ld hl,(pv_left)
	ld a,h
	or l
	jr z,pgu_more
	dec hl
	ld (pv_left),hl
	ret
pgu_more:
	call pg_total
	ld (pg_sum),a
	ld a,PW_GOAL_SEAL
	ld (pg_mark),a
	ld a,PW_ST_MORE
	jp pw_leave

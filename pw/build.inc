; The new entry's bytes, and what is done with it: a syntax step's entry goes down over the entries
; it took, the goal's goes to the tree store and the caller's block.

; Leaves with PW_ERR_SCRATCH when DE, the next byte to write, is at pt_l1 + 1 or past it.
#macro PG_ROOM
	ld a,(pt_l1)
	cp e
	ld a,(pt_l1+1)
	sbc a,d
	jp c,pg_scratch
#endmacro

; Leaves with PW_ERR_SCRATCH unless HL = DE + BC <= pt_l1 + 1 after the block. Destroys HL, A.
#macro PG_ROOM_BLOCK
	ld hl,(pt_l1)
	inc hl
	or a
	sbc hl,de
	sbc hl,bc
	jp c,pg_scratch
#endmacro

pg_build:
	ld hl,(pt_tt)
	ld de,(pg_hp)
	or a
	sbc hl,de
	ld bc,8
	or a
	sbc hl,bc
	jp c,pg_scratch
	ld (pt_e0),de
	ld hl,(pt_tt)
	dec hl
	ld (pt_l1),hl
	ld hl,8
	add hl,de
	ex de,hl
	ld hl,0
	ld (pt_nodes),hl
	ld a,(pt_kind)
	or a
	jp nz,pgb_raw
	ld a,(pt_tpg)
	out (7),a
	ld hl,(pt_tp)
	ld bc,(pt_tl)
pgt_loop:
	ld a,b
	or c
	jp z,pgt_done
	dec bc
	PG_ROOM
	ld a,(hl)
	inc hl
	cp $80
	jr nc,pgt_var
	ld (de),a
	inc de
	cp $7F
	jr nz,pgt_node
	ld a,b
	or c
	jp z,pg_bad_tree
	dec bc
	PG_ROOM
	ld a,(hl)
	inc hl
	ld (de),a
	inc de
pgt_node:
	push hl
	ld hl,pt_nodes
	inc (hl)
	jr nz,pgt_counted
	inc hl
	inc (hl)
pgt_counted:
	pop hl
	jr pgt_loop
pgt_var:
	cp $FF
	jr nz,pgt_small
	ld a,b
	or c
	jp z,pg_bad_tree
	dec bc
	ld a,(hl)
	inc hl
	add a,127
	jp c,pg_bad_tree
	jr pgt_arg
pgt_small:
	and $7F
pgt_arg:
	push hl
	push bc
	push de
	ld c,a
	call pg_slot
	inc hl
	inc hl
	ld c,(hl)
	inc hl
	ld b,(hl)
	inc hl
	ld e,(hl)
	inc hl
	ld d,(hl)
	inc hl
	inc hl
	inc hl
	push hl
	ld hl,(pt_nodes)
	add hl,de
	ld (pt_nodes),hl
	pop hl
	pop de
	push hl
	PG_ROOM_BLOCK
	pop hl
	ld a,b
	or c
	jp z,pg_bad_tree
	ldir
	pop bc
	pop hl
	jp pgt_loop
pgt_done:
	ld hl,(pt_e0)
	ld bc,8
	add hl,bc
	ex de,hl
	push hl
	or a
	sbc hl,de
	ld (pt_tl),hl
	pop de
	jr pgk_start

pgb_raw:
	ld a,(pt_tpg)
	out (7),a
	ld hl,(pt_tp)
	ld bc,(pt_tl)
	push hl
	PG_ROOM_BLOCK
	pop hl
	push de
	push bc
	push hl
	ld de,0
pgw_count:
	ld a,b
	or c
	jr z,pgw_counted
	dec bc
	ld a,(hl)
	inc hl
	inc de
	cp $7F
	jr z,pgw_escape
	cp $FF
	jr nz,pgw_count
pgw_escape:
	ld a,b
	or c
	jp z,pg_bad_tree
	dec bc
	inc hl
	jr pgw_count
pgw_counted:
	ld (pt_nodes),de
	pop hl
	pop bc
	pop de
	ldir
	jr pgk_start

; The tokens, from the record's page. DE = where they go.
pgk_start:
	ld a,(pt_rpg)
	out (7),a
	ld hl,(pt_cp)
	ld a,(pt_kind)
	or a
	jr nz,pgk_raw
	ld a,(pt_nc)
	ld c,a
	ld a,(pt_cl)
	ld b,a
	or a
	jr z,pgk_done
pgk_loop:
	PG_ROOM
	ld a,(hl)
	inc hl
	cp c
	jr nc,pgk_var
	ld (de),a
	inc de
pgk_next:
	djnz pgk_loop
	jr pgk_done
pgk_var:
	sub c
	push hl
	push bc
	push de
	ld c,a
	call pg_slot
	inc hl
	inc hl
	ld e,(hl)
	inc hl
	ld d,(hl)
	inc hl
	inc hl
	inc hl
	ld c,(hl)
	inc hl
	ld b,(hl)
	inc hl
	add hl,de
	pop de
	push hl
	PG_ROOM_BLOCK
	pop hl
	ld a,b
	or c
	jp z,pg_bad_tree
	ldir
	pop bc
	pop hl
	jr pgk_next
pgk_raw:
	ld a,(pt_cl)
	or a
	jr z,pgk_done
	ld c,a
	ld b,0
	push hl
	PG_ROOM_BLOCK
	pop hl
	ldir

; The entry is built, DE = its end. Writes its header and, for a syntax step, moves it down over the
; entries the step took and makes it the top.
pgk_done:
	ld hl,(pt_e0)
	ld bc,8
	add hl,bc
	ld bc,(pt_tl)
	add hl,bc
	ex de,hl
	push hl
	or a
	sbc hl,de
	ld (pt_ntok),hl
	pop hl
	ld hl,(pt_e0)
	ld de,(pt_prev)
	ld (hl),e
	inc hl
	ld (hl),d
	inc hl
	ld de,(pt_tl)
	ld (hl),e
	inc hl
	ld (hl),d
	inc hl
	ld de,(pt_nodes)
	ld (hl),e
	inc hl
	ld (hl),d
	inc hl
	ld de,(pt_ntok)
	ld (hl),e
	inc hl
	ld (hl),d
	ld a,(pt_final)
	or a
	jr nz,pg_out
	ld hl,(pt_tl)
	ld de,(pt_ntok)
	add hl,de
	ld bc,8
	add hl,bc
	ld b,h
	ld c,l
	ld hl,(pt_e0)
	ld de,(pt_s)
	ld a,l
	cp e
	jr nz,pgd_move
	ld a,h
	cp d
	jr z,pgd_in_place
pgd_move:
	ldir
	jr pgd_set
pgd_in_place:
	ex de,hl
	add hl,bc
	ex de,hl
pgd_set:
	ld hl,(pt_s)
	ld (pg_top),hl
	ld (pg_hp),de
	jp pg_loop

; The goal's statement is built. Refuses a goal past 255 nodes or 255 tokens with its typecode, and
; a tree that does not fit the tree store, before writing anything.
pg_out:
	ld a,(pt_nodes+1)
	or a
	jp nz,pgo_big
	ld hl,(pt_ntok)
	ld a,h
	or a
	jp nz,pgo_big
	ld a,l
	cp 255
	jp nc,pgo_big
	ld hl,(fv_tre)
	ld de,FM_TREES
	or a
	sbc hl,de
	jp c,pgo_full
	ex de,hl
	ld hl,FM_TREES_SIZE
	or a
	sbc hl,de
	jp c,pgo_full
	ld de,(pt_tl)
	inc de
	inc de
	or a
	sbc hl,de
	jp c,pgo_full
	ld de,(fv_tre)
	ld hl,(pt_tl)
	ld a,l
	ld (de),a
	inc de
	ld a,h
	ld (de),a
	inc de
	ld hl,(pt_e0)
	ld bc,8
	add hl,bc
	ld bc,(pt_tl)
	ldir
	ld a,(pv_p7)
	out (7),a
	ld de,(pv_blk)
	ld a,(pt_tc)
	ld (de),a
	inc de
	ld hl,(pt_e0)
	ld bc,8
	add hl,bc
	ld bc,(pt_tl)
	add hl,bc
	ld bc,(pt_ntok)
	ld a,b
	or c
	jr z,pgo_return
	ldir
pgo_return:
	ld a,(pt_ntok)
	inc a
	ld b,a
	ld a,(pt_kind)
	ld c,a
	ld e,0
	cp 1
	jr nz,pgo_hl
	ld a,(pt_skip)
	ld e,a
pgo_hl:
	ld hl,(pt_tl)
	ld a,(pv_iff)
	ld d,a
	ld sp,(pv_sp)
	ld a,(pv_p5)
pgo_window:
	out (5),a
pgo_window_end:
	ld a,d
	or a
	jr z,pgo_off
	xor a
	ei
	ret
pgo_off:
	xor a
	ret
pgo_big:
	ld a,PW_ST_BIG
	jp pw_leave
pgo_full:
	ld a,PW_ST_FULL
	jp pw_leave

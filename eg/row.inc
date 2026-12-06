; The rows of the goal tree: a row's goal, depth and standing, and the row of a goal. See eg.z80 for the
; contract. Both entries are one preorder walk, the order of crates/mcedit's Session::tree_order, with a
; stack of 3 bytes a level from the start of the trail area: the next sibling, the end of the siblings and
; their depth, one entry for each ancestor that has a sibling still to come.
;
; The walk's state is a block of RWV_SIZE bytes at the end of the trail area, which IX points at for the walk,
; so no variable of the session is written. Its fields, offsets from that IX:
RWV_SIZE     .equ 16
RWV_AT       .equ EG_TRAIL + EG_TRAIL_SIZE - RWV_SIZE
RWV_CUR      .equ 0      ; the goal the walk is at
RWV_DEPTH    .equ 1      ; its depth
RWV_ROW      .equ 2      ; its row
RWV_WANT_ROW .equ 3      ; the row looked for, FFh when a goal is
RWV_WANT     .equ 4      ; the goal looked for, FFh when a row is
RWV_SP       .equ 5      ; the address of the stack's top
RWV_FLOOR    .equ 7      ; the address under which the walk does not pop
RWV_ENTRY    .equ 9      ; the address of the goal's entry
RWV_FOUND    .equ 11     ; the goal found, its depth, its row and its term's offset
RWV_FOUND_D  .equ 12
RWV_FOUND_R  .equ 13
RWV_FOUND_T  .equ 14

; in: IX = the workspace, A = a row. out: see eg.z80. Destroys the rest but IX and IY.
eg_row:
	ld b,a
	ld c,$FF
	jr rw_start

; in: IX = the workspace, A = a goal. out: see eg.z80. Destroys the rest but IX and IY.
eg_row_of:
	ld c,a
	ld b,$FF
rw_start:
	ld (EG_BASE),ix
	ld a,(ix+V_STATE)
	cp EG_LIVE
	jp nz,ea_no_session
	ld a,b
	cp c
	jr c,rw_check
	ld a,c
rw_check:
	cp (ix+V_NGOAL)
	jr nc,rw_none
	EG_PTR(RWV_AT)
	push hl
	pop ix
	ld (ix+RWV_WANT_ROW),b
	ld (ix+RWV_WANT),c
	EG_PTR(EG_GOALS)
	ld (ix+RWV_ENTRY),l
	ld (ix+RWV_ENTRY+1),h
	xor a
	ld (ix+RWV_CUR),a
	ld (ix+RWV_DEPTH),a
	ld (ix+RWV_ROW),a
	EG_PTR(EG_TRAIL)
	ld (ix+RWV_SP),l
	ld (ix+RWV_SP+1),h
	ld (ix+RWV_FLOOR),l
	ld (ix+RWV_FLOOR+1),h
	ld a,(ix+RWV_WANT)
	inc a
	jr nz,rw_by_goal
rw_by_row:
	ld a,(ix+RWV_ROW)
	cp (ix+RWV_WANT_ROW)
	jr z,rw_found
	call rw_next
	jr nc,rw_by_row
	jr rw_none
rw_by_goal:
	ld a,(ix+RWV_CUR)
	cp (ix+RWV_WANT)
	jr z,rw_found
	call rw_next
	jr nc,rw_by_goal
rw_none:
	ld ix,(EG_BASE)
	ld b,(ix+V_NGOAL)
	jp ea_no_goal
rw_found:
	ld a,(ix+RWV_CUR)
	ld (ix+RWV_FOUND),a
	ld a,(ix+RWV_DEPTH)
	ld (ix+RWV_FOUND_D),a
	ld a,(ix+RWV_ROW)
	ld (ix+RWV_FOUND_R),a
	ld l,(ix+RWV_ENTRY)
	ld h,(ix+RWV_ENTRY+1)
	ld a,(hl)
	ld (ix+RWV_FOUND_T),a
	inc hl
	ld a,(hl)
	ld (ix+RWV_FOUND_T+1),a
	inc hl
	ld a,(hl)
	ld c,EG_ROW_OPEN
	and 3
	jr z,rw_out
	ld c,EG_ROW_DONE
	cp 2
	jr nc,rw_out
	ld a,(hl)
	and $FC
	jr z,rw_out
	ld a,(ix+RWV_SP)
	ld (ix+RWV_FLOOR),a
	ld a,(ix+RWV_SP+1)
	ld (ix+RWV_FLOOR+1),a
rw_below:
	call rw_next
	ld c,EG_ROW_DONE
	jr c,rw_out
	inc hl
	inc hl
	ld a,(hl)
	and 3
	jr nz,rw_below
	ld c,EG_ROW_PARTIAL
rw_out:
	ld l,(ix+RWV_FOUND_T)
	ld h,(ix+RWV_FOUND_T+1)
	ld e,(ix+RWV_FOUND)
	ld d,(ix+RWV_FOUND_D)
	ld b,(ix+RWV_FOUND_R)
	ld a,(ix+RWV_WANT)
	ld ix,(EG_BASE)
	inc a
	jr nz,rw_done
	ld b,(ix+V_NGOAL)
rw_done:
	xor a
	ret

; in: IX = the walk's block. Moves to the goal that follows in preorder, which the block then names. out: NC and
; HL = the goal's entry; or C when only the floor is left to pop, nothing changed. Destroys A, BC, DE, HL.
rw_next:
	ld l,(ix+RWV_ENTRY)
	ld h,(ix+RWV_ENTRY+1)
	inc hl
	inc hl
	ld a,(hl)
	srl a
	srl a
	jr z,rn_pop
	ld b,a
	ld de,4
	add hl,de
	ld c,(hl)
	ld a,(ix+RWV_DEPTH)
	inc a
	ld (ix+RWV_DEPTH),a
	dec b
	jr z,rn_child
	ld d,a
	ld l,(ix+RWV_SP)
	ld h,(ix+RWV_SP+1)
	ld a,c
	inc a
	ld (hl),a
	inc hl
	add a,b
	ld (hl),a
	inc hl
	ld (hl),d
	inc hl
	ld (ix+RWV_SP),l
	ld (ix+RWV_SP+1),h
rn_child:
	ld (ix+RWV_CUR),c
	ld l,c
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
	ld (ix+RWV_ENTRY),l
	ld (ix+RWV_ENTRY+1),h
	inc (ix+RWV_ROW)
	or a
	ret
rn_pop:
	ld l,(ix+RWV_SP)
	ld h,(ix+RWV_SP+1)
	ld e,(ix+RWV_FLOOR)
	ld d,(ix+RWV_FLOOR+1)
	or a
	sbc hl,de
	scf
	ret z
	add hl,de
	dec hl
	ld a,(hl)
	ld (ix+RWV_DEPTH),a
	dec hl
	ld e,(hl)
	dec hl
	ld d,(hl)
	ld c,d
	inc d
	ld a,d
	cp e
	jr z,rn_drop
	ld (hl),d
	jr rn_child
rn_drop:
	ld (ix+RWV_SP),l
	ld (ix+RWV_SP+1),h
	jr rn_child

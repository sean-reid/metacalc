; Opening a log, replaying it in slices, undo. The log is the caller's buffer, passed in HL.

; in: IX = the workspace, HL = the log, BC = its length in bytes. Checks it in the order of the
; model's Trial::open, starts a session on its theorem and checks every step's group mark, tag and
; number; the steps are replayed by eg_replay. out: A = status, Z when 0. A log that is refused
; gives EG_BAD_LOG with B = the reason (EG_LOG_LENGTH to EG_LOG_REPLAY) and DE = the step, 0 for
; the reasons that name none. A log longer than EG_LOG_MAX bytes is EG_LOG_LENGTH. Any refusal
; leaves no session. Destroys the rest but IY.
eg_open:
	ld (EG_BASE),ix
	ld (ix+V_STATE),0
	ld (ix+V_PA),l
	ld (ix+V_PA+1),h
	ld (ix+V_PA+2),c
	ld (ix+V_PA+3),b
	ld a,b
	or a
	jr nz,eo_sized
	ld a,c
	cp EG_LOG_HEADER
	jp c,eo_length
eo_sized:
	ld de,eg_log_head
	ld b,4
eo_magic:
	ld a,(de)
	cp (hl)
	jp nz,eo_bad_magic
	inc de
	inc hl
	djnz eo_magic
	ld a,(hl)
	cp 1
	jp nz,eo_bad_version
	inc hl
	push hl
	xor a
	ld hl,4
	ld bc,4
	ld de,EG_ITEM
	EG_CALL(lib_read)
	pop hl
	ret nz
	ld de,EG_ITEM
	ld b,4
eo_crc:
	ld a,(de)
	cp (hl)
	jp nz,eo_bad_library
	inc de
	inc hl
	djnz eo_crc
	ld l,(ix+V_PA)
	ld h,(ix+V_PA+1)
	ld de,12
	add hl,de
	ld c,(hl)
	inc hl
	ld a,(hl)
	or a
	jp nz,eo_length
	ld a,c
	cp EG_MAX_STEPS + 1
	jp nc,eo_length
	ld l,c
	ld h,0
	ld d,h
	ld e,c
	add hl,hl
	add hl,de
	ld de,EG_LOG_HEADER
	add hl,de
	ld e,(ix+V_PA+2)
	ld d,(ix+V_PA+3)
	or a
	sbc hl,de
	jp nz,eo_length
	ld l,(ix+V_PA)
	ld h,(ix+V_PA+1)
	ld c,(ix+V_PA+2)
	ld b,(ix+V_PA+3)
	ld de,0
eo_sum:
	ld a,(hl)
	add a,e
	ld e,a
	jr nc,$+3
	inc d
	inc hl
	dec bc
	ld a,b
	or c
	jr nz,eo_sum
	ld l,(ix+V_PA)
	ld h,(ix+V_PA+1)
	ld bc,14
	add hl,bc
	ld a,e
	sub (hl)
	ld e,a
	jr nc,$+3
	dec d
	inc hl
	ld a,e
	sub (hl)
	ld e,a
	jr nc,$+3
	dec d
	dec hl
	ld a,(hl)
	cp e
	jp nz,eo_bad_sum
	inc hl
	ld a,(hl)
	cp d
	jp nz,eo_bad_sum
	EG_CALL(lib_assertion_count)
	ret nz
	ex de,hl
	ld l,(ix+V_PA)
	ld h,(ix+V_PA+1)
	ld bc,9
	add hl,bc
	ld c,(hl)
	inc hl
	ld b,(hl)
	ld l,c
	ld h,b
	or a
	sbc hl,de
	jp nc,eo_theorem
	ld l,c
	ld h,b
	EG_CALL(lib_record)
	ret nz
	ld a,(lr_dkind)
	cp 1
	jp nz,eo_theorem
	ld l,(ix+V_PA)
	ld h,(ix+V_PA+1)
	push hl
	ld de,9
	add hl,de
	ld e,(hl)
	inc hl
	ld d,(hl)
	ex de,hl
	call eg_start
	ld ix,(EG_BASE)
	pop hl
	ret nz
	push hl
	EG_CALL(lib_assertion_count)
	pop de
	ret nz
	ld (ix+V_PA),e
	ld (ix+V_PA+1),d
	ld (ix+V_PA+2),l
	ld (ix+V_PA+3),h
	ld (ix+V_PA+4),0
eo_scan:
	ld l,(ix+V_PA)
	ld h,(ix+V_PA+1)
	ld a,(ix+V_PA+4)
	push hl
	ld de,12
	add hl,de
	cp (hl)
	pop hl
	jr z,eo_ready
	ld c,a
	ld b,0
	ld e,a
	ld d,0
	push hl
	ld h,b
	ld l,c
	add hl,hl
	add hl,de
	ld bc,EG_LOG_HEADER
	add hl,bc
	pop de
	add hl,de
	or a
	jr nz,eo_marked
	bit 7,(hl)
	jp z,eo_group_mark
eo_marked:
	inc hl
	ld c,(hl)
	inc hl
	ld b,(hl)
	bit 7,b
	jp nz,eo_tag
	ld a,b
	and $3F
	ld h,a
	ld l,c
	bit 6,b
	jr nz,eo_hyp_limit
	ld e,(ix+V_PA+2)
	ld d,(ix+V_PA+3)
	jr eo_in_range
eo_hyp_limit:
	ld e,(ix+V_NHYP)
	ld d,0
eo_in_range:
	or a
	sbc hl,de
	jp nc,eo_replay
	inc (ix+V_PA+4)
	jr eo_scan
eo_ready:
	xor a
	ret
eo_length:
	ld b,EG_LOG_LENGTH
	jr eo_whole
eo_bad_magic:
	ld b,EG_LOG_MAGIC
	jr eo_whole
eo_bad_version:
	ld b,EG_LOG_VERSION
	jr eo_whole
eo_bad_library:
	ld b,EG_LOG_LIBRARY
	jr eo_whole
eo_bad_sum:
	ld b,EG_LOG_SUM
	jr eo_whole
eo_theorem:
	ld b,EG_LOG_THEOREM
eo_whole:
	ld de,0
	jr eo_fail
eo_group_mark:
	ld b,EG_LOG_MARK
	jr eo_at
eo_tag:
	ld b,EG_LOG_TAG
	jr eo_at
eo_replay:
	ld b,EG_LOG_REPLAY
eo_at:
	ld e,(ix+V_PA+4)
	ld d,0
eo_fail:
	ld (ix+V_STATE),0
	ld a,EG_BAD_LOG
	or a
	ret

; in: IX = the workspace, HL = the log eg_open checked, BC = the most steps to replay, 0 for all.
; Does the steps from the next one, as eg_apply and eg_close do them and without appending.
; out: A = 0 when the log is done; EG_MORE, NZ, when a slice ended with steps left; EG_NO_SESSION;
; or EG_BAD_LOG with B = EG_LOG_REPLAY, C = the step's own status and DE = its position, the
; session gone. Each slice is at most BC steps. Destroys the rest but IY.
eg_replay:
	ld (EG_BASE),ix
	ld a,(ix+V_STATE)
	cp EG_LIVE
	jp nz,ea_no_session
	push hl
	ld de,12
	add hl,de
	ld e,(hl)
	inc hl
	ld d,(hl)
	pop hl
	ld a,d
	or a
	jr nz,rp_long
	ld a,e
	cp EG_MAX_STEPS + 1
	jr nc,rp_long
	ld a,b
	or c
	jr nz,rp_budget
	dec bc
rp_budget:
	push hl
	push bc
rp_next:
	pop bc
	pop de
	push de
	push bc
	ld hl,12
	add hl,de
	ld a,(ix+V_RINDEX)
	cp (hl)
	jr nc,rp_done
	ld l,a
	ld h,0
	ld c,l
	ld b,h
	add hl,hl
	add hl,bc
	ld bc,EG_LOG_HEADER
	add hl,bc
	add hl,de
	ld a,(hl)
	and $7F
	ld d,a
	inc hl
	ld c,(hl)
	inc hl
	ld b,(hl)
	bit 7,b
	jr nz,rp_tag
	ld a,b
	and $3F
	ld h,a
	ld l,c
	ld c,b
	ld a,d
	ld de,0
	bit 6,c
	jr nz,rp_close
	call eg_apply
	jr rp_stepped
rp_close:
	call eg_close
rp_stepped:
	ld ix,(EG_BASE)
	jr nz,rp_fail
	inc (ix+V_RINDEX)
	pop bc
	dec bc
	push bc
	ld a,b
	or c
	jr nz,rp_next
	pop bc
	pop hl
	ld de,12
	add hl,de
	ld a,(ix+V_RINDEX)
	cp (hl)
	jr nc,rp_ok
	ld a,EG_MORE
	or a
	ret
rp_done:
	pop bc
	pop hl
rp_ok:
	xor a
	ret
rp_long:
	ld (ix+V_STATE),0
	ld de,0
	ld bc,EG_LOG_LENGTH << 8
	ld a,EG_BAD_LOG
	or a
	ret
rp_tag:
	pop hl
	pop hl
	ld (ix+V_STATE),0
	ld e,(ix+V_RINDEX)
	ld d,0
	ld bc,EG_LOG_TAG << 8
	ld a,EG_BAD_LOG
	or a
	ret
rp_fail:
	ld c,a
	pop hl
	pop hl
	ld (ix+V_STATE),0
	ld e,(ix+V_RINDEX)
	ld d,0
	ld b,EG_LOG_REPLAY
	ld a,EG_BAD_LOG
	or a
	ret

; in: IX = the workspace with a session, HL = the log. Cuts the log before its last group, starts
; a fresh session and leaves the steps to eg_replay. out: A = 0, Z, E = the goal the group
; started on; EG_NO_SESSION; EG_UNDO_NONE when no step has the mark, nothing changed; or the
; status of eg_start, the log cut and no session. Destroys the rest but IY.
eg_undo:
	ld (EG_BASE),ix
	ld a,(ix+V_STATE)
	cp EG_LIVE
	jp nz,ea_no_session
	ld (ix+V_PA),l
	ld (ix+V_PA+1),h
	ld de,12
	add hl,de
	ld a,(hl)
	ld (ix+V_PA+2),a
	inc hl
	ld a,(hl)
	or a
	jr nz,eun_none
	ld a,(ix+V_PA+2)
	or a
	jr z,eun_none
	cp EG_MAX_STEPS + 1
	jr nc,eun_none
	ld l,(ix+V_PA)
	ld h,(ix+V_PA+1)
	ld de,EG_LOG_HEADER
	add hl,de
	ld b,a
	ld c,0
	ld d,$FF
eun_find:
	bit 7,(hl)
	jr z,eun_plain
	ld d,c
eun_plain:
	inc hl
	inc hl
	inc hl
	inc c
	djnz eun_find
	ld a,d
	inc a
	jr nz,eun_found
eun_none:
	ld a,EG_UNDO_NONE
	or a
	ret
eun_found:
	ld (ix+V_PA+3),d
	ld e,d
	ld d,0
	ld l,e
	ld h,d
	add hl,hl
	add hl,de
	ld de,EG_LOG_HEADER
	add hl,de
	ld e,(ix+V_PA)
	ld d,(ix+V_PA+1)
	add hl,de
	ld a,(hl)
	and $7F
	ld (ix+V_PA+4),a
	ld a,(ix+V_PA+2)
	sub (ix+V_PA+3)
	ld b,a
	ld e,a
	ld d,0
eun_removed:
	ld a,(hl)
	add a,e
	ld e,a
	jr nc,$+3
	inc d
	inc hl
	ld a,(hl)
	add a,e
	ld e,a
	jr nc,$+3
	inc d
	inc hl
	ld a,(hl)
	add a,e
	ld e,a
	jr nc,$+3
	inc d
	inc hl
	djnz eun_removed
	ld hl,0
	or a
	sbc hl,de
	ld b,h
	ld c,l
	ld l,(ix+V_PA)
	ld h,(ix+V_PA+1)
	push hl
	ld de,12
	add hl,de
	ld a,(ix+V_PA+3)
	ld (hl),a
	pop hl
	call eg_sum_add
	ld h,0
	ld l,(ix+V_PA+4)
	push hl
	ld l,(ix+V_THEOREM)
	ld h,(ix+V_THEOREM+1)
	call eg_start
	ld ix,(EG_BASE)
	pop de
	ret nz
	xor a
	ret

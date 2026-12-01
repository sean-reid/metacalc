; Undo: the last group of the log taken off by replaying the rest (eg_undo) or by putting back the
; copy eg_save made before it (eg_restore). The log is the caller's buffer, passed in HL.

; in: IX = the workspace, HL = the log. Cuts the log before its last group: sets the step count to
; the index of the last step with the group mark and takes the removed steps off the sum. out:
; A = 0, Z, V_PA+4 = the goal the group began on; or EG_UNDO_NONE when the log has no step with the
; mark or a step count over 96 (high byte included), the log untouched. Destroys the rest but IX,
; IY.
eg_cut:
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
	jp eg_sum_add

; in: IX = the workspace with a session, HL = the log. Cuts the log before its last group, starts
; a fresh session and leaves the steps to eg_replay. out: A = 0, Z, E = the goal the group
; started on; EG_NO_SESSION; EG_UNDO_NONE when no step has the mark, the session and the log as
; they were but V_PA to V_PA+4 and EG_BASE; or the status of eg_start, the log cut and no session.
; The copy of eg_save is gone on every status but EG_NO_SESSION and EG_UNDO_NONE. Destroys the rest
; but IY.
eg_undo:
	ld (EG_BASE),ix
	ld a,(ix+V_STATE)
	cp EG_LIVE
	jp nz,ea_no_session
	call eg_cut
	ret nz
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

; in: IX = the workspace with a session. Copies the session, the first EG_SNAP_SIZE bytes of the
; workspace, to EG_SNAP, and notes the copy as saved: valid once a step is accepted. Whatever copy
; there was is gone. out: A = 0, Z; or EG_NO_SESSION, nothing changed. Touches no port and not the
; reader. Destroys the rest but IY.
eg_save:
	ld (EG_BASE),ix
	ld a,(ix+V_STATE)
	cp EG_LIVE
	jp nz,ea_no_session
	push ix
	pop hl
	ld de,EG_SNAP
	add hl,de
	ex de,hl
	push ix
	pop hl
	ld bc,EG_SNAP_SIZE
	ldir
	ld (ix+V_SNAP),EG_SNAP_SAVED
	xor a
	ret

; in: IX = the workspace with a session, HL = the log. Cuts the log before its last group as
; eg_undo does, then puts the copy back over the session, and consumes it. out: A = 0, Z, E = the
; goal the group began on; EG_NO_SESSION; EG_NO_SNAP when the copy is not valid, nothing changed;
; or EG_UNDO_NONE when the log has no step with the mark, the session and the log as they were but
; V_PA to V_PA+4 and EG_BASE, and the copy still valid. The engine cannot check that the copy was
; taken before the last group: the caller saves before every group. Destroys the rest but IY.
eg_restore:
	ld (EG_BASE),ix
	ld a,(ix+V_STATE)
	cp EG_LIVE
	jp nz,ea_no_session
	ld a,(ix+V_SNAP)
	cp EG_SNAP_VALID
	jr nz,er_no_copy
	call eg_cut
	ret nz
	ld l,(ix+V_PA+4)
	ld h,0
	push hl
	push ix
	pop hl
	ld de,EG_SNAP
	add hl,de
	push ix
	pop de
	ld bc,EG_SNAP_SIZE
	ldir
	ld (ix+V_SNAP),0
	pop de
	xor a
	ret
er_no_copy:
	ld a,EG_NO_SNAP
	or a
	ret

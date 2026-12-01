; eg_close.

; in: IX = the workspace, A = a goal, HL = the number of one of the theorem's essential
; hypotheses. Unifies the goal with it and closes the goal. out: as eg_apply.
eg_close:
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
	ld a,(ix+V_GOALID)
	cp (ix+V_NGOAL)
	jp nc,ea_no_goal
	call eg_goal_ptr
	inc hl
	inc hl
	ld a,(hl)
	and 3
	jp nz,ea_not_open
	ld a,(ix+V_ANUM+1)
	or a
	jr nz,ec_no_hyp
	ld a,(ix+V_ANUM)
	cp (ix+V_NHYP)
	jr c,ec_hyp
ec_no_hyp:
	ld a,EG_NO_HYP
	jr ea_say
ec_hyp:
	call eg_marks
	ld a,(ix+V_GOALID)
	call eg_goal_ptr
	ld e,(hl)
	inc hl
	ld d,(hl)
	EG_LHL(0)
	add hl,de
	push hl
	ld a,(ix+V_ANUM)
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
	ld (ix+V_MODE),0
	call eg_uni
	jp nz,ea_fail
	call eg_dv
	jp nz,ea_fail
	call eg_done_commit
	ld a,(ix+V_GOALID)
	call eg_goal_ptr
	inc hl
	inc hl
	ld (hl),2
	inc hl
	ld a,(ix+V_ANUM)
	ld (hl),a
	inc hl
	ld (hl),0
	dec (ix+V_NOPEN)
	xor a
	ld (ix+V_TRAIL),a
	jp ea_done

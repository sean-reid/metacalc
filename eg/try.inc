; eg_try, the dry mode of eg_apply. See eg.z80 for the contract.

eg_try:
	ld (ix+V_TRY),1
	ld de,0
	call eg_apply
	ld ix,(EG_BASE)
	ld (ix+V_TRY),0
	cp EG_CAP_GOALS
	jr c,et_done
	cp EG_CAP_HEAP + 1
	jr c,et_caps
	cp EG_CAP_CONDS
	jr nz,et_done
et_caps:
	ld e,(ix+V_NESS)
et_done:
	or a
	ret

; The end of a try that passed the unification: the new goals closed by a hypothesis, then the
; step put back. out: A = 0 with E = the goals the step would leave open, or eg_close_equal's status.
eg_try_close:
	call eg_close_equal
	jp nz,ea_fail
	ld a,(ix+V_NOPEN)
	sub (ix+V_MARK_NOPEN)
	inc a
	ld (ix+V_TMP),a
	call eg_rollback
	ld e,(ix+V_TMP)
	xor a
	ret

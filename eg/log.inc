; The step log: append, the on-screen goal, open, replay in slices, undo. The log is the caller's
; buffer, EG_LOG_MAX bytes, passed in HL at each entry; the engine keeps no address of it.

; in: HL = the log, BC = a 16-bit amount. Adds BC to the log's sum. out: A = 0, Z. Destroys DE.
eg_sum_add:
	push hl
	ld de,14
	add hl,de
	ld a,(hl)
	add a,c
	ld (hl),a
	inc hl
	ld a,(hl)
	adc a,b
	ld (hl),a
	pop hl
	xor a
	ret

; in: IX = the workspace, HL = the log, A = a goal with 80h set on the first step of a group,
; DE = the step's word: the assertion number, or 4000h and the hypothesis index. Writes the step
; after the last, counts it and fixes the sum without a pass. out: A = status, Z when 0;
; EG_TOO_LARGE for a log of EG_MAX_STEPS steps, which is left as it was. Destroys the rest but IY.
eg_log_append:
	ld (ix+V_PA),l
	ld (ix+V_PA+1),h
	ld (ix+V_PA+2),a
	ld (ix+V_PA+3),e
	ld (ix+V_PA+4),d
	ld de,12
	add hl,de
	ld e,(hl)
	inc hl
	ld a,(hl)
	or a
	jr nz,la_full
	ld a,e
	cp EG_MAX_STEPS
	jr nc,la_full
	inc e
	dec hl
	ld (hl),e
	dec e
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
	ld a,(ix+V_PA+2)
	ld (hl),a
	ld c,a
	ld b,0
	inc hl
	ld a,(ix+V_PA+3)
	ld (hl),a
	add a,c
	ld c,a
	jr nc,$+3
	inc b
	inc hl
	ld a,(ix+V_PA+4)
	ld (hl),a
	add a,c
	ld c,a
	jr nc,$+3
	inc b
	inc bc
	ex de,hl
	jp eg_sum_add
la_full:
	ld a,EG_TOO_LARGE
	or a
	ret

; in: HL = the log, A = the goal on screen, FFh for none. Sets it and fixes the sum. out: A = 0, Z.
; Destroys the rest but IX and IY.
eg_log_screen:
	push hl
	ld de,11
	add hl,de
	ld c,(hl)
	ld (hl),a
	sub c
	ld c,a
	sbc a,a
	ld b,a
	pop hl
	jp eg_sum_add

; in: IX = the workspace with a session, HL = the log. Writes the header for the session's
; theorem: the magic, the version, the library's checksum, the theorem's number, no goal on screen,
; no steps and the sum. out: A = status, Z when 0: EG_NO_SESSION, or the reader's.
eg_log_start:
	ld (EG_BASE),ix
	push hl
	xor a
	ld hl,4
	ld bc,4
	ld de,EG_ITEM
	EG_CALL(eg_lib_read)
	pop de
	ret nz
	ld a,(ix+V_STATE)
	cp EG_LIVE
	jp nz,ea_no_session
	push de
	ld hl,eg_log_head
	ld bc,5
	ldir
	ld hl,EG_ITEM
	ld c,4
	ldir
	ld a,(ix+V_THEOREM)
	ld (de),a
	inc de
	ld a,(ix+V_THEOREM+1)
	ld (de),a
	inc de
	ld a,$FF
	ld (de),a
	inc de
	xor a
	ld b,4
lg_zero:
	ld (de),a
	inc de
	djnz lg_zero
	pop hl
	push hl
	ld bc,0
	ld e,14
lg_sum:
	ld a,(hl)
	add a,c
	ld c,a
	jr nc,$+3
	inc b
	inc hl
	dec e
	jr nz,lg_sum
	pop hl
	jp eg_sum_add

eg_log_head:
	.db "MCTP",1

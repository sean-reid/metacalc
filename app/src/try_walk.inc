; The walk of the symbol table that ts_count and ts_list (try_list.inc) share, on the Try page beside try_session.inc, with or
; without a library: the named entries from the first one to pTemp, and the test of an entry's name for MP and four upper
; case hex digits. It reads the table and the OS's pointers and writes nothing.
;
; ts_count    out: A = how many AppVars named MP and four upper case hex digits (0 to 9, A to F) the symbol table holds,
;                  archived ones too, and 255 when it holds more. Reads RAM only. Destroys every register but IY. Stack: 8 bytes, its return
;                  address and the calls to ts_is_proof, ts_nibble_high and ts_unhex. Cost on the reference OS at 6 MHz, from
;                  tests/try_session/vars.rs and count_limit.rs: 6,827 T-states with no proof, 24,143 with 16 and the 4
;                  look-alikes of vars.rs, 265,872 with 255.
;
; ts_first, ts_more, ts_below, ts_is_proof, ts_nibble_high and ts_unhex are the walk's steps; each says what it takes and
; gives above its label.

; Out: HL = the first named entry. Destroys A, DE, F.
ts_first:
	ld hl, symTable
	ld de, (progPtr)
ts_fixed:
	or a
	sbc hl, de
	jr z, ts_fixed_end
	jr c, ts_fixed_end
	add hl, de
	push de
	ld de, 9
	or a
	sbc hl, de
	pop de
	jr ts_fixed
ts_fixed_end:
	add hl, de
	ret

; In: HL = an entry's address. Out: carry set when it is an entry, clear when it is the end of the named part (HL = pTemp
; or below). HL kept. Destroys A, DE.
ts_more:
	ld de, (pTemp)
	ld a, e
	sub l
	ld a, d
	sbc a, h
	ret

; In: HL = an entry's address. Out: HL = the next entry's. Destroys A, DE, IX.
ts_below:
	push hl
	pop ix
	ld a, (ix - 6)
	add a, 7
	ld e, a
	ld d, 0
	or a
	sbc hl, de
	ret

; In: IX = an entry. Out: Z set and DE = the number when it is an AppVar named MP and four upper case hex digits, else NZ.
; Destroys A, DE.
ts_is_proof:
	ld a, (ix + 0)
	cp appVarObj
	ret nz
	ld a, (ix - 6)
	cp 6
	ret nz
	ld a, (ix - 7)
	cp 'M'
	ret nz
	ld a, (ix - 8)
	cp 'P'
	ret nz
	ld a, (ix - 9)
	call ts_nibble_high
	jr c, ts_not_proof
	ld d, a
	ld a, (ix - 10)
	call ts_unhex
	jr c, ts_not_proof
	or d
	ld d, a
	ld a, (ix - 11)
	call ts_nibble_high
	jr c, ts_not_proof
	ld e, a
	ld a, (ix - 12)
	call ts_unhex
	jr c, ts_not_proof
	or e
	ld e, a
	xor a
	ret
ts_not_proof:
	or 1
	ret

; In: A = a character. Out: A = its value times 16, carry clear; or carry set when it is not 0 to 9 or A to F.
ts_nibble_high:
	call ts_unhex
	ret c
	rlca
	rlca
	rlca
	rlca
	ret

; In: A = a character. Out: A = 0 to 15, carry clear; or carry set when it is not 0 to 9 or A to F.
ts_unhex:
	sub '0'
	ret c
	cp 10
	jr c, ts_unhex_ok
	sub 'A' - '0'
	ret c
	cp 6
	jr nc, ts_unhex_bad
	add a, 10
	ret
ts_unhex_ok:
	or a
	ret
ts_unhex_bad:
	scf
	ret

ts_count:
	ld b, 0
	call ts_first
ts_named:
	call ts_more
	jr nc, ts_counted
	push hl
	pop ix
	call ts_is_proof
	jr nz, ts_next
	inc b
	jr nz, ts_next
	dec b
ts_next:
	call ts_below
	jr ts_named
ts_counted:
	ld a, b
	ret

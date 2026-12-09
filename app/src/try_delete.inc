; The one delete of a saved proof, on the Try page beside try_list.inc: a note of the variable a person is asked about and
; the routine that deletes it only if it is still that variable. ts_del_note is called by Del on the My proofs screen and
; ts_delete by the F1 of its question (screen_myproofs_del.inc). ts_delete is the one delete a person asks for; ts_close also
; deletes the open session's log when its step count is 0. Neither routine here opens a session or reads the list index, and both
; name the variable in OP1 from its number with ts_name_log and call nothing else
; that reaches the OS but ts_far_find and, for ts_delete after every check, ts_far_delete.
;
; ts_del_note  in:  HL = the proof's number.
;              out: A = TD_NOTED (0) with carry clear, BC = the variable's length, DE = the sum word of its header, the word at
;                   offset 14. Else carry set and A = TD_ABSENT (no variable of that name), TD_ARCHIVED (it is in flash) or
;                   TD_SHORT (under 16 bytes); BC and DE are then destroyed. Destroys every register but IY.
;                   Interrupts are as they were at entry. Changes no variable, no table entry and no OS pointer.
;                   Stack, the caller's return address counted: 18 bytes on the stub OS and 32 on the reference OS.
;
; ts_delete    in:  HL = the proof's number, BC = the length ts_del_note gave, DE = the sum word it gave.
;              out: A = 0 and carry clear when the variable was deleted. Else A = TD_REFUSED (1) with carry set and nothing
;                   changed. Destroys every register but IY. Interrupts are as they were at entry. Stack, the caller's return
;                   address counted: 22 bytes on the stub OS and 36 on the reference OS.
;              The steps, in this order, with no other OS call, key wait or idle point:
;                1. OP1 = the name built from the number, type AppVar;
;                2. ts_far_find; absent is refused;
;                3. a page other than 0, an archived variable, is refused;
;                4. the variable's length word must be BC and at least 16;
;                5. its first four bytes must be "MCTP" and the word at offset 14 must be DE;
;                6. ts_far_delete at once. The delete reads HL, DE and B, which are the find's, B = 0 for a variable in RAM. C is the
;                   find's too. A and F are not the find's: A holds the high byte of the sum word noted and F its low byte.
;              No other variable is named in OP1 on this path. A deleted variable's data, its size word (2), its entry (7) and its
;              name (6) go back to free RAM, 15 more than its data, and every variable above it moves down.
;              Archived variables are never given to the OS's delete: with SP below C000h the OS resets the calculator.
;
; RAM written: OP1 (8 bytes), FAR_VARS (every far call writes it), the stack, and what the OS's find and delete write. Nothing
; of the app's other regions; ts_flag, ts_num and ts_lib are as they were.
;
; Cost on the reference OS at 6 MHz with interrupts off, measured by tests/try_session/delete_cost.rs with 16 proofs and an
; MCWORK of 8,534 bytes made after the proof: ts_del_note 6,486; ts_delete 268,338 for a proof of 19 bytes and 268,322 for one of
; 304 (the OS moves what lies above the variable, which costs the same whatever the variable's size), 7,007 for a refusal at the
; sum, 6,582 at the length, 15,869 for an absent proof.

TD_NOTED        .equ 0
TD_REFUSED      .equ 1
TD_ABSENT       .equ 1
TD_ARCHIVED     .equ 2
TD_SHORT        .equ 3
TD_MIN_LEN      .equ 16
TD_SUM          .equ 14         ; the header's sum word

ts_del_note:
	call ts_name_log
	call ts_far_find
	ld a, TD_ABSENT
	jr c, td_no
	ld a, b
	or a
	ld a, TD_ARCHIVED
	jr nz, td_no
	ex de, hl
	ld c, (hl)
	inc hl
	ld b, (hl)
	inc hl
	ld a, b
	or a
	jr nz, td_long
	ld a, c
	cp TD_MIN_LEN
	ld a, TD_SHORT
	jr c, td_no
td_long:
	ld de, TD_SUM
	add hl, de
	ld e, (hl)
	inc hl
	ld d, (hl)
	xor a
	ret
td_no:
	scf
	ret

ts_delete:
	push de
	push bc
	call ts_name_log
	call ts_far_find
td_found:
	jr c, td_drop2
	ld a, b
	or a
	jr nz, td_drop2
td_read:
	push bc
	push hl
	push de
	ld ix, 0
	add ix, sp
	ex de, hl
	ld e, (hl)
	inc hl
	ld d, (hl)
	inc hl
	ld a, e
	cp (ix + 6)
	jr nz, td_drop5
	ld a, d
	cp (ix + 7)
	jr nz, td_drop5
	or a
	jr nz, td_sized
	ld a, e
	cp TD_MIN_LEN
	jr c, td_drop5
td_sized:
	ld de, tl_magic
	ld b, 4
	call ts_same
	jr nz, td_drop5
	ld de, TD_SUM - 4
	add hl, de
	ld a, (hl)
	cp (ix + 8)
	jr nz, td_drop5
	inc hl
	ld a, (hl)
	cp (ix + 9)
	jr nz, td_drop5
	pop de
	pop hl
	pop bc
	pop af
	pop af
	call ts_far_delete
	xor a
	ret
td_drop5:
	pop af
	pop af
	pop af
td_drop2:
	pop af
	pop af
	ld a, TD_REFUSED
	scf
	ret

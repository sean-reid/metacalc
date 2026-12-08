; The saved proofs a My proofs screen lists, on the Try page beside try_session.inc: a walk of the symbol table that finds the
; AppVars named MP and four upper case hex digits, reads each one's state from its length and its first 16 bytes, and
; leaves the first 32 of them in the order the screen lists them. It makes no OS call but the flash copy of an archived
; variable's header, moves no variable and opens no session, so ts_flag, ts_num and ts_lib are as they were.
;
; ts_list  in:   HL = a buffer of 128 bytes in RAM, outside 4000h to 7FFFh and clear of FM_SCRATCH and the reader's state.
;                The library's reader must be open. With it closed the read of
;                the library's CRC is refused, and every header that passes the version check is changed.
;          out:  A = the rows written, 0 to 32. B = how many AppVars ts_count would count, 255 at the most. The buffer holds the rows,
;                4 bytes each, from its start; the bytes after them are not touched. The flags, C, D, E, H, L and IX are
;                destroyed, and so are AF', BC', DE' and HL', which the reader's calls (lib_read, lib_record) use. IY and
;                OP1 are as they were. Interrupts are as they were at entry: the reader and the OS's flash copy leave them
;                as they find them. Stack, the caller's return address counted: 12 bytes when no variable reaches the
;                reader's record or the flash copy, 18 when one reaches the record, 20 when the record's hypotheses run
;                past the reader's 32 byte window (lib_record, lhy_head, lw_need, lr_rd, lr_read), and 34 on the reference
;                OS and 20 on the stub OS when one is archived. The most is 20 on the stub OS and 34 on the reference OS.
;
; A row: the number's low byte and high byte, a flags byte, and the step count's low byte. Flags bits 0 and 1 are the state:
TL_SOUND        .equ 0      ; written against this library, for the theorem its name says
TL_CHANGED      .equ 1      ; written against another library
TL_DAMAGED      .equ 2      ; a header or a length that no save makes, or a number that is not a theorem of this library
TL_FOREIGN      .equ 3      ; under 16 bytes, or not starting with MCTP
; Bit 2 (TL_ARCHIVED) is set when the variable is archived. Bit 3 (TL_DONE) is set for a sound row whose header's byte 11
; is FEh, the finished mark. The step count is the header's low byte for a sound row and 0 for any other.
;
; The state is crates/mcui's state_of, in its order, from the number in the name, the variable's length and its first 16
; bytes: foreign, then damaged for a version other than 1, changed when the four bytes after the version are not the
; library's CRC (the library's bytes 4 to 7), then damaged for a step count over 96 or a length under 16 + 3 x steps or over
; 304, then damaged when the header's theorem is not the name's number, when the reader has no record of that number or
; when the record is an axiom, else sound. The steps and the header's sum are not read. When the reader refuses the CRC
; every header that gets that far is changed.
;
; The order is the sound rows by number, then every other row by number. When more than 32 are found the buffer keeps the
; first 32 of that order, whatever the table's order: each row is inserted in place and the 33rd falls off the end.
;
; An archived variable's entry names its page and its first byte (the flag byte of the archive record); the size word is 10
; + the name's length bytes after it and the data 2 more. The 18 bytes from the size word are copied with the OS's flash
; copy, which steps to the next page at 8000h, to FM_SCRATCH, and the variable's length is that word.
;
; RAM written: the buffer's rows; FM_SCRATCH bytes 0 to 38 (TL_VARS to TL_SIZE: the walk's state and the 18 bytes of the
; archived header); the reader's state and bounce buffer, which every call of lib_record and lib_read writes; and FAR_VARS,
; which every far call writes. Nothing else: no variable, no symbol table byte, no OS state, and ts_flag, ts_num and ts_lib
; are as they were.
;
; Cost on the reference OS at 6 MHz with interrupts off, measured by tests/try_session/list_cost.rs: 8,940 T-states with no
; proof; 219,774 with 16 proofs, 1 of them archived; 288,714 with 16, all archived. With 33 proofs all archived and made with
; the numbers rising, so that each insertion searches every row and the 33rd sorts last and falls off, 658,476. The same 33
; in RAM take 506,808; 32 in RAM take 487,978 with the numbers rising and 409,145 with them falling, which moves every row
; at each insertion. The most is with 255, the count's limit: 2,866,293 in RAM, 45 of them sound and 210 whose headers are
; sound for numbers the library does not hold, made with the numbers rising; 4,038,273 with the 255 all archived.

TL_VARS         .equ FM_SCRATCH
TL_HEAD         .equ TL_VARS            ; the size word of an archived variable and its first 16 bytes
TL_CRC          .equ TL_VARS + 18       ; the library's CRC
TL_ENT          .equ TL_VARS + 22       ; the entry being read
TL_BUF          .equ TL_VARS + 24       ; the caller's buffer
TL_NUM          .equ TL_VARS + 26       ; the entry's number
TL_LEN          .equ TL_VARS + 28       ; the variable's length
TL_SRC          .equ TL_VARS + 30       ; where its first 16 bytes are
TL_ROW          .equ TL_VARS + 32       ; the row being made, 4 bytes
TL_ROWS         .equ TL_VARS + 36       ; rows in the buffer
TL_FOUND        .equ TL_VARS + 37       ; proof-named variables seen
TL_CRC_OK       .equ TL_VARS + 38       ; 1 when TL_CRC holds the library's CRC
TL_SIZE         .equ 39
TL_MAX_ROWS     .equ 32
TL_MOST_STEPS   .equ 96
TL_ROOM         .equ 304                ; the most bytes a saved proof takes
TL_ARCHIVED     .equ 4
TL_FINISHED     .equ $FE

ts_far_flash:
	FAR_JUMP_ENTRY(ts_os_flash)
tl_far_read:
	FAR_JUMP_DATA(lib_read)

tl_magic:
	.db "MCTP"

ts_list:
	ld (TL_BUF), hl
	xor a
	ld (TL_ROWS), a
	ld (TL_FOUND), a
	ld (TL_CRC_OK), a
	ld hl, 4
	ld bc, 4
	ld de, TL_CRC
	call tl_far_read
	jr nz, tl_walk
	ld a, 1
	ld (TL_CRC_OK), a
tl_walk:
	call ts_first
tl_next:
	call ts_more
	jr nc, tl_end
	ld (TL_ENT), hl
	push hl
	pop ix
	call ts_is_proof
	jr nz, tl_skip
	ld (TL_NUM), de
	ld hl, TL_FOUND
	inc (hl)
	jr nz, tl_counted
	dec (hl)
tl_counted:
	call ts_one
tl_skip:
	ld hl, (TL_ENT)
	call ts_below
	jr tl_next
tl_end:
	ld a, (TL_FOUND)
	ld b, a
	ld a, (TL_ROWS)
	ret

; In: TL_ENT, TL_NUM. Makes the variable's row and inserts it.
ts_one:
	ld ix, (TL_ENT)
	ld hl, TL_ROW
	ld de, (TL_NUM)
	ld (hl), e
	inc hl
	ld (hl), d
	inc hl
	xor a
	ld (hl), a
	inc hl
	ld (hl), a
	ld a, (ix - 5)
	or a
	jr nz, ts_one_flash
	ld l, (ix - 3)
	ld h, (ix - 4)
	ld c, (hl)
	inc hl
	ld b, (hl)
	inc hl
	ld (TL_SRC), hl
	ld (TL_LEN), bc
	jr ts_one_state
ts_one_flash:
	ld b, a
	ld l, (ix - 6)
	ld h, 0
	ld e, (ix - 3)
	ld d, (ix - 4)
	add hl, de
	ld de, 10
	add hl, de
	ld a, TL_ARCHIVED
	ld (TL_ROW + 2), a
	ld a, b
	bit 7, h
	jr z, ts_one_copy
	res 7, h
	set 6, h
	inc a
ts_one_copy:
	ld bc, 18
	ld de, TL_HEAD
	call ts_far_flash
	ld hl, (TL_HEAD)
	ld (TL_LEN), hl
	ld hl, TL_HEAD + 2
	ld (TL_SRC), hl
ts_one_state:
	call ts_classify
	ld hl, TL_ROW + 2
	or (hl)
	ld (hl), a
	and 3
	jr z, ts_insert
	xor a
	ld (TL_ROW + 3), a

; Inserts TL_ROW among the rows of the buffer, in order, the last row falling off when there are 32.
ts_insert:
	ld hl, (TL_BUF)
	ld a, (TL_ROWS)
	ld b, a
ts_insert_find:
	ld a, b
	or a
	jr z, ts_insert_at
	call ts_before
	jr c, ts_insert_at
	ld de, 4
	add hl, de
	dec b
	jr ts_insert_find
ts_insert_at:
	ld a, (TL_ROWS)
	cp TL_MAX_ROWS
	jr c, ts_insert_open
	ld a, b
	or a
	ret z
	dec b
	jr ts_insert_move
ts_insert_open:
	inc a
	ld (TL_ROWS), a
ts_insert_move:
	ld a, b
	or a
	jr z, ts_insert_put
	add a, a
	add a, a
	ld c, a
	ld b, 0
	push hl
	add hl, bc
	dec hl
	ld d, h
	ld e, l
	inc de
	inc de
	inc de
	inc de
	lddr
	pop hl
ts_insert_put:
	ex de, hl
	ld hl, TL_ROW
	ld bc, 4
	ldir
	ret

; In: HL = a row of the buffer. Out: carry set when TL_ROW sorts before it. Destroys A, C.
ts_before:
	ld a, (TL_ROW + 2)
	and 3
	jr z, ts_before_new
	ld a, 1
ts_before_new:
	ld c, a
	inc hl
	inc hl
	ld a, (hl)
	dec hl
	dec hl
	and 3
	jr z, ts_before_row
	ld a, 1
ts_before_row:
	cp c
	jr z, ts_before_number
	ccf
	ret
ts_before_number:
	ld a, (TL_ROW)
	sub (hl)
	inc hl
	ld a, (TL_ROW + 1)
	sbc a, (hl)
	dec hl
	ret

; In: DE, HL = bytes, B = how many. Out: Z set when they are equal, HL and DE past what was compared.
ts_same:
	ld a, (de)
	cp (hl)
	ret nz
	inc de
	inc hl
	djnz ts_same
	ret

; In: TL_NUM, TL_LEN, TL_SRC = the variable's first 16 bytes. Out: A = the state, TL_ROW + 3 and bit 3 of TL_ROW + 2 set for
; a sound one. Destroys every register but IY.
ts_classify:
	ld bc, (TL_LEN)
	ld a, b
	or a
	jr nz, ts_class_head
	ld a, c
	cp 16
	jp c, ts_class_foreign
ts_class_head:
	ld hl, (TL_SRC)
	ld de, tl_magic
	ld b, 4
	call ts_same
	jp nz, ts_class_foreign
	ld a, (hl)
	cp 1
	jp nz, ts_class_damaged
	inc hl
	ld a, (TL_CRC_OK)
	or a
	jp z, ts_class_changed
	ld de, TL_CRC
	ld b, 4
	call ts_same
	jp nz, ts_class_changed
	ld ix, (TL_SRC)
	ld a, (ix + 13)
	or a
	jp nz, ts_class_damaged
	ld a, (ix + 12)
	cp TL_MOST_STEPS + 1
	jp nc, ts_class_damaged
	ld (TL_ROW + 3), a
	ld e, a
	ld d, 0
	ld l, a
	ld h, d
	add hl, hl
	add hl, de
	ld de, 16
	add hl, de
	ld de, (TL_LEN)
	ex de, hl
	or a
	sbc hl, de
	jp c, ts_class_damaged
	ld hl, (TL_LEN)
	ld de, TL_ROOM + 1
	or a
	sbc hl, de
	jp nc, ts_class_damaged
	ld l, (ix + 9)
	ld h, (ix + 10)
	ld de, (TL_NUM)
	or a
	sbc hl, de
	jp nz, ts_class_damaged
	ex de, hl
	call tyf_lib_record
	or a
	jp nz, ts_class_damaged
	ld a, (lr_dkind)
	cp 1
	jp nz, ts_class_damaged
	ld ix, (TL_SRC)
	ld a, (ix + 11)
	cp TL_FINISHED
	jr nz, ts_class_sound
	ld hl, TL_ROW + 2
	set 3, (hl)
ts_class_sound:
	ld a, TL_SOUND
	ret
ts_class_changed:
	ld a, TL_CHANGED
	ret
ts_class_damaged:
	ld a, TL_DAMAGED
	ret
ts_class_foreign:
	ld a, TL_FOREIGN
	ret

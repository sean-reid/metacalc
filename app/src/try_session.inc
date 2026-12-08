; The proving session's two AppVars, on the Try page (page_try.inc), the fifth code page. Every OS call goes
; through a stub of this page to a thin routine of the entry page (try_os.inc); everything else is
; here.
;
; The workspace is MCWORK, TS_WSIZE bytes: the engine's memory, EG_SIZE bytes (eg/ram.inc), and after it the block the
; Try screen owns, CB_SIZE bytes (screen_try_scan.inc says what is in it; this file only makes room). The engine never
; reads or writes past EG_SIZE, and the block lies wholly inside the variable, so the rule that the workspace must not
; wrap past FFFFh covers both. The log is MP and the
; theorem's assertion number as four uppercase hex digits, EG_LOG_MAX bytes while the session is
; open: the header and steps of crates/mcedit's Trial::save, which eg_log_start, eg_log_append and
; eg_open take as their buffer. A log at rest is cut to EG_LOG_HEADER + 3 x its steps, which is the
; saved proof; a log with no step is deleted. Both are AppVars in RAM, so they show only in the
; memory menu's AppVars.
;
; A new log holds a step count of 0 from the moment it exists, and nothing else is set until eg_log_start writes
; the header: a close before that deletes it, whatever the heap held under it.
;
; Session. ts_open makes both and notes the theorem's number in ts_flag and ts_num, three bytes at
; the end of SCR_VARS that the check job's variables stop short of, which survive a key wait and
; are zeroed by app_putaway. ts_close ends the session and is the only thing that does. One session
; at a time: ts_open closes the one that is open first. The six bytes before them, ts_lib, are the
; Try screen's: the library's assertion count and its CRC as store_get_own takes them, which the
; screen's enter writes (ty_library, screen_try_marks.inc) and this file never reads.
;
; Rule for every caller: a pointer into either variable is good until the next OS call that makes,
; deletes, resizes or archives a variable, a key wait or an idle point, whichever is first, since
; any of them may move the variable. A key press, an idle slice and a draw each call ts_find once
; and use its addresses at once, with no OS call between and none of the entries below but the
; engine's, which make none.
;
; Status, in A, with carry clear for 0 and 1 and set for the rest:
TS_NEW          .equ 0      ; open: both made, the log's step count is 0 and its other bytes are the heap's
TS_SAVED        .equ 1      ; open: the log was there, grown to EG_LOG_MAX; the caller checks its header
TS_DAMAGED      .equ 2      ; open: the log is shorter than a header or longer than EG_LOG_MAX
TS_NO_RAM       .equ 3      ; open: not enough free RAM, nothing made or changed
TS_NONE         .equ 4      ; find: no session is open, or a variable of it is missing
TS_ARCHIVED     .equ 5      ; open: the log is archived
;
; ts_open     in:  HL = the theorem's number
;             out: A = status. TS_NEW: BC = 0. TS_SAVED: BC = the log's own length before the growth to EG_LOG_MAX, which is
;                  what ts_abort cuts it back to, so a refused open leaves the variable as it was, byte for byte; ts_handed gives
;                  the length eg_open takes. Every other
;                  register is destroyed and so is OP1. A session already open is closed first.
;                  TS_NEW needs TS_WSIZE + EG_LOG_MAX + 2 x TS_OVERHEAD + TS_SLACK bytes free
;                  (8,869), checked once before anything is made, workspace first and then log;
;                  TS_SAVED needs TS_WSIZE + TS_OVERHEAD + TS_SLACK (8,550) and the growth of the log,
;                  checked once before the log is grown and the workspace made. A step is saved in
;                  place, since the log is already EG_LOG_MAX long and eg_log_append writes inside
;                  it; no step makes an OS call, and no _InsertMem follows the workspace, which it
;                  would move across a copy of 8,534 bytes. TS_DAMAGED and TS_ARCHIVED make and change no variable. ts_num holds the theorem's number after every status, TS_NO_RAM included, and ts_flag stays 0 until a session is open. An archived log is
;                  TS_ARCHIVED whatever its length.
; ts_find     out: A = 0, HL = the workspace's base, DE = the log's first byte, BC = the log's
;                  length, carry clear; or TS_NONE with carry set. Destroys every register but IY, and OP1.
; ts_close    out: nothing. Deletes MCWORK, if there, then cuts the log of the open session to
;                  EG_LOG_HEADER + 3 x the step count of its header, or deletes it when the count
;                  is 0. A log that is archived, shorter than that or has a count over EG_MAX_STEPS is
;                  left as it is. With no session open it does the first part only, so it is safe
;                  to call twice and at the start of the app, where it finds MCWORK left by an app
;                  that did not close it. Destroys every register but IY, and OP1.
; The walk of the symbol table and ts_count are in try_walk.inc, which page_try.inc includes after this file.
; Cost in T-states on the reference OS at 6 MHz, pinned by the tests of tests/try_session/vars.rs:
; ts_open 85,354 new, 50,591 saved with a 304 byte log, 453,172 saved with a 100 byte log (the
; insert moves what lies above it); ts_find 12,953; ts_close 86,422 with 1 or 2 steps, 54,603 with
; 96 (nothing to cut), 5,228 with no session open (5,465 through far_ts_close, which every launch
; and putaway pays); ts_count 6,827 with no proof, 24,143 with 16 and the 4 look-alikes of vars.rs.
TS_OVERHEAD     .equ 15     ; a symbol table entry of 13 bytes and the size word
TS_SLACK        .equ 1      ; the byte store_open also keeps free
TS_MAGIC        .equ $A5
TS_STEPS        .equ 12     ; the step count in the log's header

CB_MAX          .equ 200    ; entries of the candidate list
CB_NEXT         .equ 0
CB_COUNT        .equ 2
CB_DONE         .equ 3
CB_GOAL         .equ 4
CB_KLEN         .equ 5
CB_MARK         .equ 6
CB_UNK          .equ 7
CB_ARITY        .equ 8
CB_ARITY_SIZE   .equ 64
CB_KEY          .equ CB_ARITY + CB_ARITY_SIZE
CB_KEY_SIZE     .equ 192
CB_LIST         .equ CB_KEY + CB_KEY_SIZE
CB_LIST_SIZE    .equ CB_MAX * 3
CB_SIZE         .equ CB_LIST + CB_LIST_SIZE
TS_WSIZE         .equ EG_SIZE + CB_SIZE
#if CB_KEY_SIZE != EG_ITEM_SIZE
 .error "the block's key is the engine's item buffer's size"
#endif
#if CB_SIZE != 864
 .error "the block is the scan's 8 bytes, the 64 packed arities, the 192 byte key and 200 entries of 3 bytes"
#endif
#if TS_WSIZE + EG_LOG_MAX + (2 * TS_OVERHEAD) + TS_SLACK > $FFFF
 .error "the session's needs do not fit 16 bits"
#endif

ts_lib          .equ (SCR_VARS + SCR_VARS_SIZE - SESSION_VARS_SIZE)
ts_flag         .equ (ts_lib + 6)
ts_num          .equ (ts_flag + 1)
#ifdef LIBRARY
#if (SCR_USED + CK_USED) > (SCR_VARS_SIZE - SESSION_VARS_SIZE)
 .error "the session's nine bytes overlap the check job's variables"
#endif
#endif

ts_far_find:
	FAR_JUMP_ENTRY(ts_os_find)
ts_far_enough:
	FAR_JUMP_ENTRY(ts_os_enough)
ts_far_create:
	FAR_JUMP_ENTRY(ts_os_create)
ts_far_delete:
	FAR_JUMP_ENTRY(ts_os_delete)
ts_far_insert:
	FAR_JUMP_ENTRY(ts_os_insert)
ts_far_cut:
	FAR_JUMP_ENTRY(ts_os_cut)

ts_work_name:
	.db appVarObj, "MCWORK", 0

; Out: OP1 = MCWORK.
ts_name_work:
	ld hl, ts_work_name
	ld de, OP1
	ld bc, 8
	ldir
	ret

; In: HL = a theorem's number. Out: OP1 = its log's name. Destroys A, DE, HL.
ts_name_log:
	ld de, OP1
	ld a, appVarObj
	ld (de), a
	inc de
	ld a, 'M'
	ld (de), a
	inc de
	ld a, 'P'
	ld (de), a
	inc de
	ld a, h
	call ts_hex_byte
	ld a, l
	call ts_hex_byte
	xor a
	ld (de), a
	ret
ts_hex_byte:
	push af
	rrca
	rrca
	rrca
	rrca
	call ts_hex
	pop af
ts_hex:
	and $0F
	add a, '0'
	cp '9' + 1
	jr c, ts_hex_put
	add a, 'A' - '9' - 1
ts_hex_put:
	ld (de), a
	inc de
	ret

ts_open:
	push hl
	call ts_close
	pop hl
	ld (ts_num), hl
	call ts_name_log
	call ts_far_find
	jr c, ts_make
	ld a, b
	or a
	jr z, ts_ram
	ld a, TS_ARCHIVED
	scf
	ret
ts_ram:
	ex de, hl
	ld e, (hl)
	inc hl
	ld d, (hl)
	inc hl
	ld b, h
	ld c, l
	push bc
	push de
	ld hl, EG_LOG_MAX
	or a
	sbc hl, de
	jr c, ts_bad_pop
	ld a, d
	or a
	jr nz, ts_sized
	ld a, e
	cp EG_LOG_HEADER
	jr c, ts_bad_pop
ts_sized:
	push hl
	ld de, TS_WSIZE + TS_OVERHEAD + TS_SLACK
	add hl, de
	call ts_far_enough
	pop hl
	jr c, ts_full_pop
	pop de
	pop bc
	push de
	ld a, h
	or l
	jr z, ts_work
	push bc
	push hl
	ld h, b
	ld l, c
	add hl, de
	ex de, hl
	pop hl
	call ts_far_insert
	pop hl
	dec hl
	ld (hl), EG_LOG_MAX >> 8
	dec hl
	ld (hl), EG_LOG_MAX & $FF
ts_work:
	call ts_name_work
	ld hl, TS_WSIZE
	call ts_far_create
	pop bc
	ld a, TS_SAVED
	jr ts_opened
ts_make:
	ld hl, TS_WSIZE + EG_LOG_MAX + (2 * TS_OVERHEAD) + TS_SLACK
	call ts_far_enough
	jr c, ts_full
	call ts_name_work
	ld hl, TS_WSIZE
	call ts_far_create
	ld hl, (ts_num)
	call ts_name_log
	ld hl, EG_LOG_MAX
	call ts_far_create
	ld hl, TS_STEPS + 2
	add hl, de
	ld bc, 0
	ld (hl), c
	inc hl
	ld (hl), b
	ld a, TS_NEW
ts_opened:
	push af
	ld a, TS_MAGIC
	ld (ts_flag), a
	pop af
	or a
	ret
ts_bad_pop:
	pop de
	pop bc
ts_bad:
	ld a, TS_DAMAGED
	scf
	ret
ts_full_pop:
	pop de
	pop bc
ts_full:
	ld a, TS_NO_RAM
	scf
	ret

; In: BC = a log's first byte, DE = its length before ts_open grew it, EG_LOG_HEADER to EG_LOG_MAX. Destroys A and F. Out: HL = the length
; eg_open takes: EG_LOG_HEADER + 3 x the header's count when the log is longer than that and the count is at most EG_MAX_STEPS, which
; a crash leaves at the size Try made it at, else DE. BC and DE are kept. The growth inserts past the old end, so the count is the one the log had.
ts_handed:
	ld hl, TS_STEPS
	add hl, bc
	ld a, (hl)
	inc hl
	ld h, (hl)
	ld l, a
	ld a, h
	or a
	jr nz, tsc_whole
	ld a, l
	cp EG_MAX_STEPS + 1
	jr nc, tsc_whole
	push de
	ld d, h
	ld e, l
	add hl, hl
	add hl, de
	ld de, EG_LOG_HEADER
	add hl, de
	pop de
	push hl
	or a
	sbc hl, de
	pop hl
	ret c
tsc_whole:
	ld h, d
	ld l, e
	ret

ts_find:
	ld a, (ts_flag)
	cp TS_MAGIC
	jr nz, ts_gone
	call ts_name_work
	call ts_far_find
	jr c, ts_gone
	ld a, b
	or a
	jr nz, ts_gone
	inc de
	inc de
	push de
	ld hl, (ts_num)
	call ts_name_log
	call ts_far_find
	jr c, ts_gone_pop
	ld a, b
	or a
	jr nz, ts_gone_pop
	ex de, hl
	ld c, (hl)
	inc hl
	ld b, (hl)
	inc hl
	ex de, hl
	pop hl
	xor a
	ret
ts_gone_pop:
	pop hl
ts_gone:
	ld a, TS_NONE
	scf
	ret

ts_close:
	call ts_name_work
	call ts_far_find
	call nc, ts_far_delete
	ld a, (ts_flag)
	cp TS_MAGIC
	ret nz
	xor a
	ld (ts_flag), a
	ld hl, (ts_num)
	call ts_name_log
	call ts_far_find
	ret c
	ld a, b
	or a
	ret nz
	ex de, hl
	ld e, (hl)
	inc hl
	ld d, (hl)
	inc hl
	ld a, d
	or a
	jr nz, ts_sized_close
	ld a, e
	cp EG_LOG_HEADER
	ret c
ts_sized_close:
	push hl
	ld bc, TS_STEPS
	add hl, bc
	ld c, (hl)
	inc hl
	ld b, (hl)
	pop hl
	ld a, b
	or a
	ret nz
	ld a, c
	cp EG_MAX_STEPS + 1
	ret nc
	or a
	jr nz, ts_cut
	ld hl, (ts_num)
	call ts_name_log
	call ts_far_find
	jp ts_far_delete
ts_cut:
	push hl
	ld h, b
	ld l, c
	add hl, hl
	add hl, bc
	ld bc, EG_LOG_HEADER
	add hl, bc
	pop bc
ts_cut_to:
	ex de, hl
	or a
	sbc hl, de
	ret z
	ret c
	push bc
	push de
	ex de, hl
	add hl, bc
	call ts_far_cut
	pop de
	pop hl
	dec hl
	ld (hl), d
	dec hl
	ld (hl), e
	ret

; In: HL = the log's length before ts_open grew it (ts_open's BC). Deletes MCWORK, clears the session flag and cuts the log of the
; session back to HL, the bytes the growth added, so the variable is as it was; a log that is archived, missing or not longer than HL is
; left as it is. Destroys every register but IY, and OP1.
ts_abort:
	push hl
	call ts_name_work
	call ts_far_find
	call nc, ts_far_delete
	xor a
	ld (ts_flag), a
	ld hl, (ts_num)
	call ts_name_log
	call ts_far_find
	jr c, ts_abort_end
	ld a, b
	or a
	jr nz, ts_abort_end
	ex de, hl
	ld e, (hl)
	inc hl
	ld d, (hl)
	inc hl
	pop bc
	push hl
	ld h, b
	ld l, c
	pop bc
	jr ts_cut_to
ts_abort_end:
	pop hl
	ret

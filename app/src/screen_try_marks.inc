; The Try screen's reading of the status table (screen_try.inc has the kind's header). The rule is the theorem list's: a
; theorem is unchecked unless the status table is this library's and holds a value for it. The library's assertion
; count and CRC lie in ts_lib (try_session.inc) from the enter on, and every lookup hands them to store_get_own, which
; tests the table it reads, so nothing is kept of the table between two lookups: one that a check run, a delete, an
; archive or another library's app has changed since the last lookup is read as it is now.

; In: TY_LOG, a log whose header eg_log_start wrote or eg_open accepted. Writes ts_lib: the reader's assertion count
; and the header's CRC. Out: A = 0, or the reader's status with ts_lib as it was. Destroys every register but IY.
ty_library:
	call tyf_lib_assertion_count
	or a
	ret nz
	ld (ts_lib), hl
	ld hl, (TY_LOG)
	ld de, 5
	add hl, de
	ld de, ts_lib + 2
	ld bc, 4
	ldir
	xor a
	ret

; In: HL = an assertion's number. Out: A = 0 for one a step may use, which is an axiom, or a theorem the table holds
; as checked (1 or 3); 1 for a theorem it holds as unchecked or has no answer for (no table, an archived one, another
; library's, a damaged one, a number past its count, a record the reader refuses); 2 for a theorem it holds as failed.
; Z is set by A. The record is read only when the table does not say checked. Destroys every register but IY.
ty_status:
	push hl
	ld de, ts_lib
	call tyf_store_get_own
	pop hl
	ld c, 1
	or a
	jr nz, tys_kind
	or b
	jr z, tys_kind
	ld c, a
	cp 2
	jr z, tys_kind
	xor a
	ret
tys_kind:
	push bc
	call tyf_lib_record
	pop bc
	or a
	jr nz, tys_theorem
	ld a, (lr_dkind)
	or a
	ret z
tys_theorem:
	ld a, c
	or a
	ret

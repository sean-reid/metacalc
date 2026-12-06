; The exits and the slow paths of lib_scan's window. See scanloop.inc.

; The end of a run: the walk ends at the end of the bare run, else the bare run starts.
lsc_limit:
	ld hl,(lsc_end)
	or a
	sbc hl,de
	ld a,LIB_SCAN_END
	jp z,lsc_leave_blk
	ld hl,(lsc_end)
	ld (lsc_lim),hl
	ld a,(lsc_bare_pg)
	ld (lsc_epg),a
	ld hl,(lsc_bare_ad)
	ld (lsc_ead),hl
	xor a
	ld (lsc_f1+1),a
	ld (lsc_f1+2),a
	ld (lsc_f2+1),a
	ld (lsc_f2+2),a
	jp lsc_loop

; An entry whose number and child bytes lie on both sides of the end of a chunk.
lsc_eslow:
	ld a,(lsc_epg)
	out (7),a
	ld e,(hl)
	inc hl
	ld d,(hl)
	dec a
	out (7),a
	ld a,($8000)
	ld b,a
	ld a,($8001)
	ld c,a
	ex af,af'
	out (7),a
	ex af,af'
	ld hl,$8002
	ld a,(lsc_epg)
	dec a
	ld (lsc_epg),a
	ld (lsc_ead),hl
	jp lsc_entry

; The rows of an entry that may cross the end of a chunk, 8 bytes read one at a time into lsc_r and
; lsc_rnew with their fourth bytes. in: B = the page, HL = the address.
lsc_rslow:
	ld a,b
	exx
	ld d,a
	ld hl,lsc_r
	ld b,8
	exx
lsc_rsl:
	exx
	ld a,d
	out (7),a
	exx
	ld a,(hl)
	inc hl
	bit 6,h
	jr z,lsc_rsl2
	ld hl,$8000
	exx
	dec d
	exx
lsc_rsl2:
	ex af,af'
	out (7),a
	ex af,af'
	exx
	ld (hl),a
	inc hl
	dec b
	jr z,lsc_rsl4
	ld a,b
	cp 4
	jr nz,lsc_rsl3
	ld hl,lsc_rnew
lsc_rsl3:
	exx
	jr lsc_rsl
lsc_rsl4:
	ld h,SCAN_PAGE
	exx
	ld a,(lsc_r+3)
	ld hl,lsc_rnew+3
	or (hl)
	jp lsc_rdone

; in: A = the status. Puts port 7 back, then, with lsc_leave_blk, writes the block, then puts port 5
; and the interrupt state back.
lsc_bad:
	ld a,LIB_ERR_BAD
lsc_leave:
	ex af,af'
	out (7),a
	ex af,af'
	ld (lsc_stat),a
	jr lsc_out
lsc_leave_blk:
	ex af,af'
	out (7),a
	ex af,af'
	ld (lsc_stat),a
	ld hl,(lsc_blk)
	ld de,(lsc_n)
	ld (hl),e
	inc hl
	ld (hl),d
	inc hl
	inc hl
	inc hl
	ld de,(lsc_bud)
	ld (hl),e
	inc hl
	ld (hl),d
lsc_out:
	ld a,(lsc_p5)
	out (5),a
lsc_win_end:
	ld a,(lsc_iff)
	or a
	ld hl,(lsc_hit)
	ld a,(lsc_stat)
	jr z,lsc_ret
	ei
lsc_ret:
	or a
	ret

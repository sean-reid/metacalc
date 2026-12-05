; The window of lib_scan: the loop over the places of the walk, which runs with interrupts off and the spare
; page in bank C. Nothing here pushes, pops, calls or returns until lsc_out.

lsc_loop:
	ld hl,(lsc_n)
	ld de,(lsc_lim)
	or a
	sbc hl,de
	jp z,lsc_limit
	ld hl,(lsc_bud)
	ld a,h
	or l
	ld a,LIB_SCAN_MORE
	jp z,lsc_leave_blk
	ld hl,(lsc_ead)
	ld a,h
	cp $BF
	jr nz,lsc_efast
	ld a,l
	cp $FE
	jp z,lsc_eslow
lsc_efast:
	ld a,(lsc_epg)
	out (7),a
	ld e,(hl)
	inc hl
	ld d,(hl)
	inc hl
	ld b,(hl)
	inc hl
	ld c,(hl)
	inc hl
	ex af,af'
	out (7),a
	ex af,af'
	ld a,h
	cp $C0
	jr nz,lsc_eset
	ld hl,$8000
	ld a,(lsc_epg)
	dec a
	ld (lsc_epg),a
lsc_eset:
	ld (lsc_ead),hl
lsc_entry:
	ld hl,(lsc_bound)
	or a
	sbc hl,de
	jp c,lsc_skip
	jp z,lsc_skip
	ld a,b
	cp $80
	jr z,lsc_pos2
	ld hl,lsc_f1
	cp (hl)
	jr z,lsc_pos2
	inc hl
	and (hl)
	inc hl
	cp (hl)
	jp nz,lsc_skip
lsc_pos2:
	ld a,c
	cp $80
	jr z,lsc_try
	ld hl,lsc_f2
	cp (hl)
	jr z,lsc_try
	inc hl
	and (hl)
	inc hl
	cp (hl)
	jp nz,lsc_skip
lsc_try:
	ld (lsc_hit),de
	ld hl,(lsc_bud)
	ld a,h
	or a
	jr nz,lsc_afford
	ld a,l
	cp LSC_COMPARE_UNITS
	jr nc,lsc_afford
	ld hl,(lsc_n)
	ld de,(lsc_n0)
	or a
	sbc hl,de
	ld a,LIB_SCAN_MORE
	jp nz,lsc_leave_blk
	ld hl,LSC_COMPARE_UNITS
lsc_afford:
	ld de,LSC_COMPARE_UNITS
	or a
	sbc hl,de
	ld (lsc_bud),hl
	ld hl,(lsc_hit)
	xor a
	add hl,hl
	rla
	add hl,hl
	rla
	ld de,(lsc_base)
	add hl,de
	ld c,a
	ld a,(lsc_base+2)
	adc a,c
	LSC_CONV()
	ld b,a
	ld a,h
	cp $BF
	jr nz,lsc_rfast
	ld a,l
	cp $F9
	jp nc,lsc_rslow
lsc_rfast:
	ld a,b
	ld (lsc_rowpg),a
	out (7),a
	ld e,(hl)
	inc hl
	ld d,(hl)
	inc hl
	ld a,(hl)
	inc hl
	ld b,(hl)
	inc hl
	ex af,af'
	out (7),a
	ex af,af'
	ld (lsc_r),de
	ld (lsc_r+2),a
	ld c,b
	ld a,(lsc_rowpg)
	out (7),a
	ld e,(hl)
	inc hl
	ld d,(hl)
	inc hl
	ld a,(hl)
	inc hl
	ld b,(hl)
	ex af,af'
	out (7),a
	ex af,af'
	ld (lsc_rnew),de
	ld (lsc_rnew+2),a
	ld a,b
	or c
lsc_rdone:
	jp nz,lsc_bad
	ld hl,(lsc_r)
	ld de,(ls_tr+6)
	or a
	sbc hl,de
	ld a,(ls_tr+8)
	ld c,a
	ld a,(lsc_r+2)
	sbc a,c
	jp c,lsc_bad
	ld hl,(lsc_rnew)
	ld a,(lsc_rnew+2)
	ld de,(lsc_r)
	or a
	sbc hl,de
	ld c,a
	ld a,(lsc_r+2)
	ld b,a
	ld a,c
	sbc a,b
	jp c,lsc_bad
	or a
	jp nz,lsc_bad
	ld a,h
	cp $41
	jp nc,lsc_bad
	cp $40
	jr nz,lsc_dok
	ld a,l
	or a
	jp nz,lsc_bad
lsc_dok:
	ex de,hl
	ld hl,(lsc_secend)
	ld bc,(lsc_rnew)
	or a
	sbc hl,bc
	ld a,(lsc_rnew+2)
	ld c,a
	ld a,(lsc_secend+2)
	sbc a,c
	jp c,lsc_bad
	ld hl,(lsc_r)
	ld a,(lsc_r+2)
	LSC_CONV()
	ld b,a
	ld a,l
	add a,e
	ld c,a
	ld a,h
	adc a,d
	jp c,lsc_bad
	cp $C0
	jr c,lsc_noclamp
	jp nz,lsc_bad
	ld a,c
	or a
	jp nz,lsc_bad
	ld a,$C0
lsc_noclamp:
	ld d,a
	ld e,c
	ld a,b
	out (7),a
	ld b,d
	ld c,e
	ld de,0
lsc_hw:
	ld a,h
	cp b
	jr c,lsc_hw1
	jr nz,lsc_hwend
	ld a,l
	cp c
	jr nc,lsc_hwend
lsc_hw1:
	ld a,(hl)
	or a
	jr z,lsc_hz
	ld d,h
	ld e,l
	cp $FE
	jr z,lsc_hnone
	cp $FF
	jr z,lsc_hlong
	inc hl
	add a,l
	ld l,a
	jr nc,lsc_hw
	inc h
	jr lsc_hw
lsc_hnone:
	inc hl
	jr lsc_hw
lsc_hlong:
	inc hl
	ld a,(hl)
	inc hl
	ld h,(hl)
	ld l,a
	add hl,de
	jp c,lsc_bad
	inc hl
	inc hl
	inc hl
	jr lsc_hw
lsc_hz:
	ld a,b
	cp $C0
	jp nz,lsc_bad
lsc_hzl:
	ld a,(hl)
	or a
	jp nz,lsc_bad
	inc hl
	ld a,h
	cp $C0
	jr nz,lsc_hzl
lsc_hwend:
	or a
	sbc hl,bc
	jr z,lsc_hok
	jp nc,lsc_bad
lsc_hok:
	ld a,d
	or e
	jp z,lsc_next
	ex de,hl
	ld a,(hl)
	cp $FE
	jp z,lsc_next
	inc hl
	cp $FF
	jr nz,lsc_cstart
	inc hl
	inc hl
lsc_cstart:
	ld de,SCAN_GOAL
	ld bc,1
lsc_cmp:
	bit 6,h
	jp nz,lsc_bad
	bit 7,(hl)
	jr nz,lsc_cavar
	ld a,(de)
	cp $FF
	jr z,lsc_cunk
	cp (hl)
	jp nz,lsc_next
	inc hl
	inc e
	LSC_ARITY()
	dec bc
	add a,c
	ld c,a
	jr nc,lsc_c1
	inc b
lsc_c1:
	ld a,b
	or c
	jr nz,lsc_cmp
	jp lsc_match
lsc_cavar:
	ld a,(hl)
	inc a
	jp z,lsc_bad
	inc hl
	dec bc
	exx
	ld c,1
	exx
lsc_gsk:
	ld a,(de)
	inc e
	cp $80
	jr c,lsc_gsyn
	cp $FF
	jr nz,lsc_gleaf
	inc e
lsc_gleaf:
	exx
	dec c
	exx
	jr nz,lsc_gsk
	jr lsc_cnext
lsc_gsyn:
	LSC_ARITY()
	exx
	add a,c
	dec a
	ld c,a
	exx
	jr nz,lsc_gsk
lsc_cnext:
	ld a,b
	or c
	jr nz,lsc_cmp
	jp lsc_match
lsc_cunk:
	inc e
	inc e
	exx
	ld bc,1
	exx
lsc_ask:
	bit 6,h
	jp nz,lsc_bad
	ld a,(hl)
	inc hl
	cp $80
	jr nc,lsc_aleaf
	cp $7F
	jp z,lsc_bad
	LSC_ARITY()
	exx
	add a,c
	ld c,a
	jr nc,lsc_ask1
	inc b
lsc_ask1:
	dec bc
	ld a,b
	or c
	exx
	jr nz,lsc_ask
	jr lsc_ucont
lsc_aleaf:
	cp $FF
	jp z,lsc_bad
	exx
	dec bc
	ld a,b
	or c
	exx
	jr nz,lsc_ask
lsc_ucont:
	dec bc
	jr lsc_cnext
lsc_match:
	ex af,af'
	out (7),a
	ex af,af'
	ld hl,(lsc_hit)
	ld de,(lsc_syn)
	or a
	sbc hl,de
	jr z,lsc_adv
	ld hl,(lsc_n)
	inc hl
	ld (lsc_n),hl
	xor a
	jp lsc_leave_blk
lsc_next:
	ex af,af'
	out (7),a
	ex af,af'
	jr lsc_adv
lsc_skip:
	ld hl,(lsc_bud)
	dec hl
	ld (lsc_bud),hl
lsc_adv:
	ld hl,(lsc_n)
	inc hl
	ld (lsc_n),hl
	jp lsc_loop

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

; The window of lib_scan: the loop over the places of the walk, which runs with interrupts off and the spare
; page in bank C. Nothing here pushes, pops, calls or returns until lsc_out.

lsc_loop:
	ld hl,(lsc_lim)
	ld de,(lsc_n)
	or a
	sbc hl,de
	jp z,lsc_limit
	ld b,h
	ld c,l
	ld hl,(lsc_bud)
	ld a,h
	or l
	ld a,LIB_SCAN_MORE
	jp z,lsc_leave_blk
	or a
	sbc hl,bc
	add hl,bc
	jr nc,lsc_m1
	ld b,h
	ld c,l
lsc_m1:
	ld hl,(lsc_ead)
	ld a,h
	cp $C0
	jr nz,lsc_nowrap
	ld hl,$8000
	ld (lsc_ead),hl
	ld a,(lsc_epg)
	dec a
	ld (lsc_epg),a
lsc_nowrap:
	xor a
	sub l
	ld l,a
	ld a,$C0
	sbc a,h
	ld h,a
	srl h
	rr l
	srl h
	rr l
	or a
	sbc hl,bc
	add hl,bc
	jr nc,lsc_m2
	ld b,h
	ld c,l
lsc_m2:
	ld a,b
	or a
	ld a,c
	jr z,lsc_m3
	ld a,255
lsc_m3:
	or a
	jr nz,lsc_m4
	inc a
lsc_m4:
	ld b,a
	ld (lsc_b0),a
	ld ix,(lsc_bound)
	exx
	ld bc,(lsc_f1)
	ld a,(lsc_f1+2)
	ld d,a
	ld hl,(lsc_f2+1)
	ld a,(lsc_f2)
	ld e,a
	exx
	ld hl,(lsc_ead)
	ld a,(lsc_epg)
	out (7),a
	ld a,h
	cp $BF
	jr nz,lsc_sl
	ld a,l
	cp $FE
	jp z,lsc_xs
lsc_sl:
	ld e,(hl)
	inc hl
	ld d,(hl)
	inc hl
lsc_bt:
	ld a,e
	sub ixl
	ld a,d
	sbc a,ixh
	jr nc,lsc_sk
	ld a,(hl)
	inc hl
	ld c,(hl)
	inc hl
	exx
	cp $80
	jr z,lsc_p2
	cp c
	jr z,lsc_p2
	and b
	cp d
	jr nz,lsc_rf
lsc_p2:
	exx
	ld a,c
	exx
	cp $80
	jr z,lsc_pt
	cp e
	jr z,lsc_pt
	and l
	cp h
	jr nz,lsc_rf
lsc_pt:
	exx
	jr lsc_wb
lsc_rf:
	exx
	djnz lsc_sl
	jr lsc_wb
lsc_sk:
	inc hl
	inc hl
	djnz lsc_sl
lsc_wb:
	in a,(7)
	ex af,af'
	out (7),a
	ex af,af'
	ld (lsc_epg),a
	ld (lsc_ead),hl
	ld a,(lsc_b0)
	sub b
	ld c,a
	ld a,b
	ld b,0
	ld hl,(lsc_n)
	add hl,bc
	ld (lsc_n),hl
	ld hl,(lsc_bud)
	or a
	sbc hl,bc
	ld (lsc_bud),hl
	or a
	jp z,lsc_loop
	exx
	ld h,SCAN_PAGE
	exx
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
lsc_adv:
	ld hl,(lsc_n)
	inc hl
	ld (lsc_n),hl
	jp lsc_loop
#include "lib/scanexit.inc"

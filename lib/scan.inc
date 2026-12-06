; The candidate scan. See lib.z80 for the contract.

#if (LIB_BOUNCE & $FF) == 0
#if LIB_BOUNCE_SIZE != 256
 .error "lib_scan needs a 256 byte bounce buffer"
#endif
#include "lib/scanhelp.inc"

lib_scan:
	ld (lsc_blk),hl
	ld (lsc_gsrc),de
	call lr_need
	ret nz
	ld a,b
	or a
	jp nz,lr_bad_arg
	ld a,c
	or a
	jp z,lr_bad_arg
	cp SCAN_GOAL_MAX + 1
	jp nc,lr_bad_arg
	ld (lsc_glen),a
	ld hl,(lsc_blk)
	ld d,h
	ld e,l
	ld bc,8
	call lr_chkbuf
	ret nz
	ld de,(lsc_gsrc)
	ld a,(lsc_glen)
	ld c,a
	ld b,0
	call lr_chkbuf
	ret nz
	ld hl,(lsc_blk)
	ld e,(hl)
	inc hl
	ld d,(hl)
	inc hl
	ld (lsc_n),de
	ld e,(hl)
	inc hl
	ld d,(hl)
	inc hl
	ld (lsc_bound),de
	ld e,(hl)
	inc hl
	ld d,(hl)
	inc hl
	ld (lsc_bud),de
	ld e,(hl)
	inc hl
	ld d,(hl)
	ld (lsc_asrc),de
	ld bc,SCAN_ARITY_BYTES
	call lr_chkbuf
	ret nz
	ld hl,(lsc_bud)
	ld a,h
	or l
	jp z,lr_bad_arg
	ld a,(ls_have)
	and LS_TREES
	jp z,lsx_nothing
	ld a,(ls_have)
	and LS_CAND
	jp z,lsx_nothing
	ld hl,(lsc_bound)
	ld de,(lr_count)
	or a
	sbc hl,de
	jp nc,lr_bad_index
lsc_start:
	ld hl,(ls_tr_n)
	ld a,h
	or a
	jp nz,lsc_refused
	ld a,l
	cp 128
	jp nc,lsc_refused
	ld (lsc_nsx),a
	ld hl,(lsc_gsrc)
	ld a,(lsc_glen)
	ld b,a
	ld c,1
lsc_vloop:
	ld a,b
	or a
	jp z,lr_bad_arg
	dec b
	ld a,(hl)
	inc hl
	cp $80
	jr nc,lsc_vleaf
	ld e,a
	ld a,(lsc_nsx)
	cp e
	jp z,lr_bad_arg
	jp c,lr_bad_arg
	ld a,e
	call lsc_ram_arity
	add a,c
	dec a
	ld c,a
	jr lsc_vnode
lsc_vleaf:
	cp $FF
	jr nz,lsc_vdec
	ld a,b
	or a
	jp z,lr_bad_arg
	dec b
	inc hl
lsc_vdec:
	dec c
lsc_vnode:
	ld a,c
	or a
	jr z,lsc_vend
	ld a,b
	cp c
	jp c,lr_bad_arg
	jr lsc_vloop
lsc_vend:
	ld a,b
	or a
	jp nz,lr_bad_arg
	ld hl,(lsc_gsrc)
	ld a,(hl)
	cp $FF
	jp z,lr_bad_arg
	ld hl,$FFFF
	ld (lsc_syn),hl
	cp $80
	jr nc,lsc_runs
	ld l,a
	ld h,0
	ld d,h
	ld e,l
	add hl,hl
	add hl,de
	inc hl
	inc hl
	xor a
	ld de,ls_tr
	call lsx_add3
	jp c,lr_bad
	ld de,lr_hdr
	ld bc,2
	call lr_rd
	ret nz
	ld hl,(lr_hdr)
	ld (lsc_syn),hl
lsc_runs:
	ld hl,(lsc_gsrc)
	ld a,(hl)
	cp $80
	jr nc,lsc_rvar
	ld l,a
	ld h,0
	add hl,hl
	ld bc,4
	add hl,bc
	xor a
	ld de,ls_co
	call lsx_add3
	jp c,lr_bad
	ld de,lr_hdr
	ld bc,4
	call lr_rd
	ret nz
	jr lsc_rtops
lsc_rvar:
	ld hl,0
	ld (lr_hdr),hl
	ld (lr_hdr+2),hl
lsc_rtops:
	ld hl,(ls_tr_n)
	add hl,hl
	ld bc,4
	add hl,bc
	xor a
	ld de,ls_co
	call lsx_add3
	jp c,lr_bad
	ld de,lr_ent
	ld bc,2
	call lr_rd
	ret nz
	ld hl,(ls_co)
	ld a,(ls_co+2)
	ld de,lr_tr
	ld bc,2
	call lr_rd
	ret nz
	ld hl,(lr_tr)
	ld de,(lr_hdr+2)
	or a
	sbc hl,de
	jp c,lr_bad
	ld hl,(lr_tr)
	ld de,(lr_ent)
	or a
	sbc hl,de
	jp c,lr_bad
	ld b,h
	ld c,l
	ld hl,(lr_hdr+2)
	ld de,(lr_hdr)
	or a
	sbc hl,de
	jp c,lr_bad
	ld (lsc_lim),hl
	add hl,bc
	jp c,lr_bad
	ld (lsc_end),hl
	ld de,(lsc_n)
	or a
	sbc hl,de
	jp c,lr_bad_index
	jr nz,lsc_inwalk
	ld a,LIB_SCAN_END
	or a
	ret
lsc_inwalk:
	ld hl,(ls_tr_n)
	add hl,hl
	ld bc,6
	add hl,bc
	xor a
	ld de,ls_co
	call lsx_add3
	jp c,lr_bad
	ld (lsc_r),hl
	ld (lsc_r+2),a
	ld hl,(lsc_n)
	ld de,(lsc_lim)
	or a
	sbc hl,de
	jr c,lsc_first
	ld de,(lr_ent)
	add hl,de
	ld de,(lsc_end)
	ld (lsc_lim),de
	ld a,1
	jr lsc_cur
lsc_first:
	ld hl,(lr_hdr)
	ld de,(lsc_n)
	add hl,de
	xor a
lsc_cur:
	ld (lsc_rowpg),a
	call lsc_entry_at
	ld (lsc_epg),a
	ld (lsc_ead),hl
	ld hl,(lr_ent)
	call lsc_entry_at
	ld (lsc_bare_pg),a
	ld (lsc_bare_ad),hl
	ld hl,(ls_tr_n)
	ld d,h
	ld e,l
	add hl,hl
	add hl,de
	inc hl
	inc hl
	xor a
	ld de,ls_tr
	call lsx_add3
	jp c,lr_bad
	ld (lsc_base),hl
	ld (lsc_base+2),a
	ld hl,ls_tr+3
	call lsx_ld3
	ld de,ls_tr
	call lsx_add3
	jp c,lr_bad
	ld (lsc_secend),hl
	ld (lsc_secend+2),a
	ld hl,(lsc_gsrc)
	ld a,(hl)
	cp $80
	jr nc,lsc_kvar
	call lsc_ram_arity
	ld b,a
	ld hl,(lsc_gsrc)
	inc hl
	ld de,lsc_f1
	or a
	jr z,lsc_k0
	call lsc_class
	ld a,b
	cp 2
	jr c,lsc_k1
	ld hl,(lsc_gsrc)
	inc hl
	call lsc_skip_term
	ld de,lsc_f2
	call lsc_class
	jr lsc_kdone
lsc_k0:
	ld hl,lsc_f1
	call lsc_class_none
lsc_k1:
	ld hl,lsc_f2
	call lsc_class_none
	jr lsc_kdone
lsc_kvar:
	ld hl,lsc_f1
	call lsc_class_unk
	ld hl,lsc_f2
	call lsc_class_unk
lsc_kdone:
	ld a,(lsc_rowpg)
	or a
	jr z,lsc_kset
	xor a
	ld (lsc_f1+1),a
	ld (lsc_f1+2),a
	ld (lsc_f2+1),a
	ld (lsc_f2+2),a
lsc_kset:
	ld hl,(lsc_n)
	ld (lsc_n0),hl
	ld a,i
	jp pe,lsc_ion
	ld a,i
	jp pe,lsc_ion
	xor a
	jr lsc_iset
lsc_ion:
	ld a,1
lsc_iset:
	ld (lsc_iff),a
lsc_di:
	di
	in a,(7)
	ld (lsc_p7),a
	ex af,af'
	in a,(5)
	ld (lsc_p5),a
lsc_win:
	ld a,LIB_SPARE_PAGE
	out (5),a
lsc_copy:
	ld hl,(lsc_gsrc)
	ld de,SCAN_GOAL
	ld a,(lsc_glen)
	ld c,a
	ld b,0
	ldir
lsc_zero:
	ld hl,(lsc_asrc)
	ld de,SCAN_ARITY
	ld bc,SCAN_ARITY_BYTES
	ldir
lsc_packed:
	exx
	ld h,SCAN_PAGE
	exx
	jp lsc_loop
lsc_refused:
	ld a,LIB_SCAN_REFUSED
	or a
	ret

#include "lib/pack.inc"
#include "lib/scanloop.inc"
#endif

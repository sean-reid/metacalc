; The candidate scan. See lib.z80 for the contract.

#if (LIB_BOUNCE & $FF) == 0
#if LIB_BOUNCE_SIZE != 256
 .error "lib_scan needs a 256 byte bounce buffer"
#endif
SCAN_GOAL_MAX       .equ 192
SCAN_ARITY_BYTES    .equ 64
SCAN_GOAL           .equ LIB_BOUNCE
SCAN_ARITY          .equ LIB_BOUNCE + SCAN_GOAL_MAX
SCAN_PAGE           .equ LIB_BOUNCE >> 8

lsc_blk              .equ lr_bufp
lsc_asrc             .equ lr_scratch
lsc_gsrc             .equ lr_cn
lsc_glen             .equ lr_len
lsc_nsx              .equ lr_cnt
lsc_n                .equ lr_n
lsc_end              .equ lr_sr
lsc_bud              .equ lr_q
lsc_r                .equ lr_tr
lsc_rnew             .equ lr_ent
lsc_rowpg            .equ lr_sbase
lsc_rowad            .equ lr_n1
lsc_row4             .equ lr_dest
lsc_syn              .equ lr_want
lsc_hit              .equ lr_src
lsc_stat             .equ lr_n2
lsc_p5               .equ lr_old5
lsc_p7               .equ lr_page1
lsc_iff              .equ lr_iff
lsc_secend           .equ ls_te

; in: A:HL = a library offset. out: A = the port 7 page of its chunk, HL = its address in bank B.
; Destroys B and C.
#macro LSC_CONV()
	ld c,a
	ld a,h
	rlca
	rlca
	and 3
	ld b,a
	ld a,c
	add a,a
	add a,a
	or b
	ld b,a
	ld a,(lr_page)
	sub b
	ld b,a
	ld a,h
	and $3F
	or $80
	ld h,a
	ld a,b
#endmacro

; in: A = a syntax index below 80h. out: A = its arity, from the packed table in the bounce buffer.
; Destroys the flags and L'.
#macro LSC_ARITY()
	exx
	srl a
	ld l,a
	set 7,l
	set 6,l
	ld a,(hl)
	jr nc,$+6
	rrca
	rrca
	rrca
	rrca
	and $0F
	exx
#endmacro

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
	ld (lsc_end),de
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
	ld hl,(lsc_end)
	ld de,(lr_count)
	or a
	sbc hl,de
	jp nc,lr_bad_index
	ld hl,(lsc_end)
	ld de,(lsc_n)
	or a
	sbc hl,de
	jp c,lr_bad_index
	jr nz,lsc_start
	ld a,LIB_SCAN_END
	or a
	ret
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
	push hl
	ld hl,(lsc_asrc)
	ld d,0
	srl e
	push af
	add hl,de
	pop af
	ld a,(hl)
	pop hl
	jr nc,lsc_vlow
	rrca
	rrca
	rrca
	rrca
lsc_vlow:
	and $0F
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
	jr nc,lsc_rows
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
lsc_rows:
	ld a,(lsc_nsx)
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
	ld (ls_ts),hl
	ld (ls_ts+2),a
	ld hl,(lsc_n)
	xor a
	add hl,hl
	rla
	add hl,hl
	rla
	ld de,ls_ts
	call lsx_add3
	jp c,lr_bad
	ld (ls_ts),hl
	ld (ls_ts+2),a
	call lsx_entry4
	ret nz
	ld (lsc_r),hl
	ld (lsc_r+2),a
	ld hl,ls_tr+3
	call lsx_ld3
	ld de,ls_tr
	call lsx_add3
	jp c,lr_bad
	ld (lsc_secend),hl
	ld (lsc_secend+2),a
	ld de,lsc_r
	call lr_cmp24
	jp c,lr_bad
	ld hl,(lsc_r)
	ld a,(lsc_r+2)
	ld de,ls_tr+6
	call lr_cmp24
	jp c,lr_bad
	ld hl,(ls_ts)
	ld a,(ls_ts+2)
	ld bc,4
	call lr_adv
	LSC_CONV()
	ld (lsc_rowpg),a
	ld (lsc_rowad),hl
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

lib_pack:
	ld (lsc_asrc),hl
	ld (lsc_blk),de
	call lr_need
	ret nz
	ld de,(lsc_asrc)
	ld bc,128
	call lr_chkbuf
	ret nz
	ld de,(lsc_blk)
	ld bc,SCAN_ARITY_BYTES
	call lr_chkbuf
	ret nz
	ld a,(ls_have)
	and LS_TREES
	jp z,lsx_nothing
	ld hl,(ls_tr_n)
	ld a,h
	or a
	jr nz,lsc_refused
	ld a,l
	cp 128
	jr nc,lsc_refused
	ld hl,(lsc_blk)
	ld d,h
	ld e,l
	ld (hl),0
	inc de
	ld bc,SCAN_ARITY_BYTES - 1
	ldir
	ld a,(ls_tr_n)
	or a
	ret z
	ld b,a
	ld hl,(lsc_asrc)
	ld de,(lsc_blk)
lpk_loop:
	ld a,(hl)
	inc hl
	cp 16
	jr nc,lsc_refused
	ld c,a
	dec b
	jr z,lpk_store
	ld a,(hl)
	inc hl
	cp 16
	jr nc,lsc_refused
	rlca
	rlca
	rlca
	rlca
	or c
	ld c,a
	dec b
lpk_store:
	ld a,c
	ld (de),a
	inc de
	ld a,b
	or a
	jr nz,lpk_loop
lpk_done:
	xor a
	ret

#include "lib/scanloop.inc"
#endif

; The candidate scan's constants, macros and helpers. See lib.z80 for the contract.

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
lsc_b0               .equ lr_cnt
lsc_ixs              .equ lr_scratch
lsc_n                .equ lr_n
lsc_bound            .equ lr_sr
lsc_bud              .equ lr_q
lsc_r                .equ lr_tr
lsc_rnew             .equ lr_ent
lsc_epg              .equ lr_sbase
lsc_ead              .equ lr_n1
lsc_rowpg            .equ lr_k
lsc_syn              .equ lr_want
lsc_hit              .equ lr_src
lsc_stat             .equ lr_n2
lsc_p5               .equ lr_old5
lsc_p7               .equ lr_page1
lsc_iff              .equ lr_iff
lsc_secend           .equ ls_te
lsc_base             .equ ls_ts
lsc_n0               .equ lr_hdr
lsc_end              .equ lr_hdr + 2
lsc_f2               .equ lr_dest
lsc_lim              .equ lr_dest + 3
lsc_f1               .equ lr_xa
lsc_bare_pg          .equ lr_sid
lsc_bare_ad          .equ lr_xc
LSC_COMPARE_UNITS    .equ 8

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

; in: A = a syntax index below the syntax count. out: A = its arity, from the packed table in the
; caller's RAM at lsc_asrc. Destroys DE and the flags. Bit 6 of D carries the odd flag across the
; address sum; a table in bank B has it clear.
lsc_ram_arity:
	ld e,a
	srl e
	ld a,(lsc_asrc+1)
	ld d,a
	jr nc,lsc_ram_even
	set 6,d
lsc_ram_even:
	ld a,(lsc_asrc)
	add a,e
	ld e,a
	jr nc,lsc_ram_addr
	inc d
lsc_ram_addr:
	bit 6,d
	res 6,d
	ld a,(de)
	jr z,lsc_ram_low
	rrca
	rrca
	rrca
	rrca
lsc_ram_low:
	and $0F
	ret

; in: HL = the first byte of a whole term of the goal. out: HL = the byte after it. Destroys AF, C
; and DE.
lsc_skip_term:
	ld c,1
lsc_skt:
	ld a,(hl)
	inc hl
	cp $80
	jr nc,lsc_skt_leaf
	call lsc_ram_arity
	add a,c
	dec a
	ld c,a
	jr nz,lsc_skt
	ret
lsc_skt_leaf:
	cp $FF
	jr nz,lsc_skt_dec
	inc hl
lsc_skt_dec:
	dec c
	jr nz,lsc_skt
	ret

; in: HL = the first byte of a child of the goal's root, DE = a filter triple (w, m, v). Writes the
; triple the entry byte e is tested with: e passes when it is 80h, or w, or (e and m) is v.
; Destroys AF, DE and HL.
lsc_class:
	ld a,(hl)
	ex de,hl
	cp $FF
	jr z,lsc_class_unk
	cp $80
	jr nc,lsc_class_var
	ld (hl),$7F
	inc hl
	ld (hl),$FF
	inc hl
	ld (hl),a
	ret
lsc_class_var:
	ld (hl),$80
	inc hl
	ld (hl),$FF
	inc hl
	ld (hl),$80
	ret
lsc_class_unk:
	ld (hl),$80
	inc hl
	ld (hl),0
	inc hl
	ld (hl),0
	ret

; in: HL = a filter triple. Writes the triple for a position the goal's root has no child at.
lsc_class_none:
	ld (hl),$7F
	inc hl
	ld (hl),$FF
	inc hl
	ld (hl),$FF
	ret

; in: HL = an entry index. out: A = the port 7 page and HL = the address in bank B of the entry,
; with lsc_r = the offset of the first entry. Destroys BC and DE.
lsc_entry_at:
	xor a
	add hl,hl
	rla
	add hl,hl
	rla
	ld de,lsc_r
	call lsx_add3
	LSC_CONV()
	ret


; lib_pack: the arities of the syntax axioms packed for lib_scan.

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

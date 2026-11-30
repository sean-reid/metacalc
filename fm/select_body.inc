; Sits in the padding of the tail of the one byte form block ui_tw1 (ui/jumpblocks.inc).
; Holds select_body, fm_hdr7 and nb_alloc.

; in: fv_hdr. out: HL = the address of byte 7 of the selected statement's header. Only L changes, so
; byte 7 must not cross a 256-byte boundary: the slots at FM_HDR are 8-aligned, and fv_nohdr, at
; FM_RAM+$D7, ends with byte 7 at FM_RAM+$DE. Destroys AF.
fm_hdr7:
	ld hl,(fv_hdr)
	ld a,l
	add a,7
	ld l,a
	ret

; in: A = the node count of the table about to be built. out: Z with fv_np at its first row in the
; FIRST plane, or NZ with A = FM_ERR_LIMIT when the assertion's tables would pass FM_MAX_NODES.
nb_alloc:
	ld c,a
	ld b,0
	ld hl,(fv_nused)
	add hl,bc
	ld de,FM_MAX_NODES+1
	or a
	sbc hl,de
	jr c,na_fit
	ld a,FM_ERR_LIMIT
	or a
	ret
na_fit:
	ld hl,(fv_nused)
	ld de,FM_FIRST
	add hl,de
	ld (fv_np),hl
	xor a
	ret

; in: E = the statement, as fm_statement numbers it.
select_body:
	call fm_need
	jp nz,fm_fail
	ld a,e
	inc a
	jr z,sl_conclusion
	ld a,e
	ld hl,fv_nhyps
	cp (hl)
	jr nc,sl_index
	ld hl,fv_last
	cp (hl)
	jr c,sl_go
	inc a
	jr sl_go
sl_conclusion:
	ld a,(fv_last)
	inc a
	jr z,sl_index
	dec a
sl_go:
	ld hl,fv_curn
	ld (hl),$FF
	call sel_index
	jp fm_leave
sl_index:
	ld a,FM_ERR_INDEX
	jp fm_fail

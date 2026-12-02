; The draw of an unknown, from ly_draw's dw_first and dw_ell, which an ellipsis takes too: the
; codes of "?" and the number's digits join the run in place of the ellipsis code.

; dw_first for an unknown. in: the shadow registers active with HL' at the record's flags byte, A =
; the record's id byte. Goes on as dw_first does, to dw_unk_put.
dw_unk_first:
	push af
	inc hl
	dec b
	exx
	jr dw_unk_put

; dw_ell for an unknown. in: the shadow registers active with HL' at the record's flags byte, D' = its
; gap, AF' = its id byte in A. A gap of 0 is a hidden unknown: it is passed over as dw_split passes a
; hidden token. Otherwise starts a run as dw_ell does when the gap is not 1, then goes on to
; dw_unk_put.
dw_unk_ell:
	ld a,d
	or a
	jr nz,dw_unk_live
	inc hl
	dec b
	jp dw_next
dw_unk_live:
	ex af,af'
	push af
	inc hl
	dec b
	ld a,d
	cp 1
	exx
	jr z,dw_unk_put
	ld (fv_gap),a
	call dw_flush
	ld a,(fv_gap)
	ld l,a
	ld h,0
	add hl,de
	ld (fv_x),hl
	ld de,FM_SCRATCH

; Puts the codes of the unknown whose number is on the stack at the end of the run, DE, after the cut
; dw_put makes. out: DE = past the codes, the shadow registers active again with HL' at the next
; record, jumped on to dw_next. Destroys AF BC HL. Pushes 2 bytes while dw_flush runs and 4 in un_codes.
dw_unk_put:
	ld hl,-FM_SCRATCH-FM_RUN_MAX
	add hl,de
	jr nc,dw_unk_room
	call dw_flush
	inc de
	ld (fv_x),de
	ld de,FM_SCRATCH
dw_unk_room:
	pop af
	ex de,hl
	call un_codes
	ex de,hl
	exx
	jp dw_next

; Sits in the padding of the head of the one byte form block ui_tw6 (ui/jumpblocks.inc).
; Holds nb_done and fm_cached.

; in: fv_limit = the width. out: C and A = the line count fm_count kept for the selected statement
; when it is current and was counted at that width, else NC. Destroys AF DE HL.
fm_cached:
	ld a,(fv_count)
	or a
	ret z
	call fm_hdr7
	bit FM_COUNTED,(hl)
	jr z,fc_no
	call ct_slot
	ld de,FM_MAX_STMTS
	add hl,de
	ld a,(fv_limit)
	cp (hl)
	jr nz,fc_no
	or a
	sbc hl,de
	ld a,(hl)
	scf
	ret
fc_no:
	or a
	ret

; in: A = the node count of the table just built at fv_np. Marks the statement built and clears the
; fold flags of its rows.
nb_done:
	push af
	ld c,a
	ld b,0
	ld hl,(fv_nused)
	ld de,FM_FOLDS
	add hl,de
	ld d,h
	ld e,l
	inc de
	ld (hl),0
	dec bc
	ld a,b
	or c
	jr z,nd_one
	ldir
nd_one:
	pop af
	ld hl,(fv_hdr)
	inc hl
	inc hl
	inc hl
	ld (hl),a
	inc hl
	ld de,(fv_nused)
	ld (hl),e
	inc hl
	ld (hl),d
	ld hl,(fv_nused)
	ld c,a
	ld b,0
	add hl,bc
	ld (fv_nused),hl
	ld b,a
	xor a
	jp nb_exit

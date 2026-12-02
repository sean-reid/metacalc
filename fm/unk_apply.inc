; The fold and the clip over a statement that holds an unknown: the loop fo_apply and the tail of
; clip_apply run when fv_unk is set. An unknown's record keeps its bit FM_UNKNOWN while it is shown or
; hidden. The ellipsis that takes an unknown's record, a fold's first token or the clip's cut, keeps its
; number in the id byte and holds bit 5 of the flags in place of FM_UNKNOWN, which the draw does not
; read, so the next rewrite finds the unknown again.

; fo_apply's loop for a statement that holds an unknown. in: HL = the first record, B = the records,
; fv_ta, fv_prev and the fold state set up as fo_apply sets them. A record that is not an unknown goes
; through ap_loop alone. An unknown goes through it with the width of "?N" and FM_PAD_VAR in the symbol
; tables' entries for its number, put back after, so it is shown with that width, hidden with width 0 or
; made the ellipsis as a token of its place is; then its flags are FM_UNK_FLAGS, or the ellipsis flags with
; bit 5 set. The entries hold the unknown's values for that one call of ap_loop with B = 1, which has no exit
; but its return and reads the tables for this record alone, and interrupts are off for the session, so
; nothing else reads them before they are put back. out: as ap_loop. Destroys all but IX, IY. Pushes 8
; bytes besides what ap_loop, fo_find and un_width push.
au_loop:
	ld a,b
	or a
	ret z
	push hl
	inc hl
	inc hl
	inc hl
	ld a,(hl)
	pop hl
	and (1<<FM_UNKNOWN) | $20
	jr nz,au_unk
	push bc
	ld b,1
	call ap_loop
	pop bc
	dec b
	jr au_loop
au_unk:
	push bc
	push hl
	ld a,(hl)
	call un_width
	pop hl
	ld e,(hl)
	ld d,FM_SYMF>>8
	ld c,a
	ld a,(de)
	ld b,a
	push bc
	ld a,FM_PAD_VAR
	ld (de),a
	dec d
	ld a,(de)
	push af
	ld a,c
	ld (de),a
	push de
	ld b,1
	call ap_loop
	pop de
	pop af
	ld (de),a
	inc d
	pop bc
	ld a,b
	ld (de),a
	dec hl
	bit FM_ELLIPSIS,(hl)
	jr z,au_flags
	set 5,(hl)
	jr au_next
au_flags:
	ld (hl),FM_UNK_FLAGS
au_next:
	inc hl
	pop bc
	dec b
	jr au_loop

; clip_apply's tail for a statement that holds an unknown. in: HL = the flags byte of the record that
; becomes the ellipsis, with its width and gap written, fv_kb, fv_count and fv_tok as clip_apply has
; them. Writes the ellipsis flags, with bit 5 set when the record was an unknown, and hides every later
; record, an unknown's flags FM_UNK_FLAGS and any other's its symbol's, then jumps to ca_done.
cu_unk:
	ld a,(hl)
	and (1<<FM_UNKNOWN) | $20
	ld a,FM_PAD_VAR | (1<<FM_ELLIPSIS)
	jr z,cu_ell
	or $20
cu_ell:
	ld (hl),a
	inc hl
	push hl
	ld a,(fv_count)
	ld l,a
	ld h,0
	add hl,hl
	add hl,hl
	ld de,(fv_tok)
	add hl,de
	ex de,hl
	pop hl
cu_hide:
	ld a,l
	cp e
	jr nz,cu_one
	ld a,h
	cp d
	jp z,ca_done
cu_one:
	ld c,(hl)
	inc hl
	ld (hl),0
	inc hl
	ld (hl),0
	inc hl
	ld a,(hl)
	and (1<<FM_UNKNOWN) | $20
	ld a,FM_UNK_FLAGS
	jr nz,cu_set
	ld b,FM_SYMF>>8
	ld a,(bc)
	and $0F
cu_set:
	ld (hl),a
	inc hl
	jr cu_hide

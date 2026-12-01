; Sits in the padding of the tail of the one byte form block ui_tw3 (ui/jumpblocks.inc).

; Finds the next outermost folded node from node fv_ni on. out: fv_fa = its ellipsis token, fv_fb =
; the last token it hides, or fv_fa = $FF when there is none; fv_ni = the node after its subtree.
; Destroys all but IX, IY.
fo_find:
	ld a,(fv_ni)
	ld c,a
	ld de,3*FM_PLANE
	call fo_row
fi_loop:
	ld a,(fv_tcnt)
	cp c
	jr z,fi_none
	ld a,(hl)
	or a
	jr nz,fi_found
	inc hl
	inc c
	jr fi_loop
fi_none:
	ld (fv_ni),a
	ld a,$FF
	ld (fv_fa),a
	ret
fi_found:
	ld a,c
	ld de,0
	call fo_row
	ld a,(hl)
	ld b,a
	ld a,c
	or a
	jr nz,fi_first
	inc b
fi_first:
	ld a,b
	ld (fv_fa),a
	ld de,FM_PLANE
	add hl,de
	ld a,(hl)
	ld (fv_fb),a
	add hl,de
	ld d,(hl)
fi_skip:
	inc c
	ld a,(fv_tcnt)
	cp c
	jr z,fi_end
	inc hl
	ld a,(hl)
	cp d
	jr z,fi_end
	jr nc,fi_skip
fi_end:
	ld a,c
	ld (fv_ni),a
	ret

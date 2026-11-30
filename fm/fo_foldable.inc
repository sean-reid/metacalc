; Sits in the padding of the tail of the two byte form block ui_tv4 (ui/jumpblocks.inc).

; in: A = a node below the count. out: NZ when it is foldable. Destroys AF DE HL.
fo_foldable:
	ld e,a
	inc a
	ld hl,fv_tcnt
	cp (hl)
	jr nc,ff_no
	ld a,e
	ld de,2*FM_PLANE
	call fo_row
	ld a,(hl)
	inc hl
	cp (hl)
	jr c,ff_yes
ff_no:
	xor a
	ret
ff_yes:
	or 1
	ret

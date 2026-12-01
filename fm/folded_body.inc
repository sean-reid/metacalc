; Sits in the padding of the head of the two byte form block ui_tv7 (ui/jumpblocks.inc).
; Holds folded_body and cu_step.

; Steps from a token to the next on its line. in: HL = the gap of the token, D = its x, E = its end.
; out: the same for the next token. Keeps B.
cu_step:
	inc hl
	inc hl
	inc hl
	ld a,(hl)
	inc hl
	ld c,(hl)
	ld d,a
	ld a,e
	add a,c
	ld e,a
	add a,d
	ld d,e
	ld e,a
	ret

; in: E = a node. out: B = bit 0 its flag, bit 1 set when it is foldable, bit 2 set when it is hidden
; inside a folded node.
folded_body:
	call fm_need
	jp nz,fm_fail
	ld a,e
	ld (fv_fn),a
	call fo_node
	jp nz,fm_fail
	ld a,(fv_fn)
	ld de,3*FM_PLANE
	call fo_row
	ld a,(hl)
	and 1
	ld b,a
	ld a,(fv_fn)
	call fo_foldable
	jr z,fo_nofold
	set 1,b
fo_nofold:
	ld a,(fv_fn)
	call fo_effective
	ld hl,fv_fn
	cp (hl)
	jr z,fo_shown
	set 2,b
fo_shown:
	xor a
	jp fm_leave

; The tree reader's arm for the escape FFh.

; fm_tree_node's FFh, reached from tnd_escape with HL past both bytes, C two less and DE = 127 plus the
; byte after the FFh. fv_um is nb_put's: 1 when the put statement being read held an unknown. In such a
; statement (header byte 6 is FM_PUT_TREE) the two bytes are a leaf, the unknown of the second byte's
; number: B = 1, DE = the number. The number FFh is NZ with A = FM_ERR_TREE and HL and C as they came
; in to fm_tree_node. A library statement and a put statement without an unknown read the escape as
; a variable, 127 plus the byte, 71 T-states from tnd_escape's jump to tnd_symbol with fv_um clear. Pushes 2 bytes.
tnd_ff:
	ld a,(fv_um)
	or a
	jr z,tf_library
	push hl
	ld hl,(fv_hdr)
	ld a,6
	add a,l
	ld l,a
	ld a,(hl)
	pop hl
	cp FM_PUT_TREE
	jr nz,tf_library
	ld a,e
	add a,129
	inc a
	jr z,tf_ffh
	dec a
	ld e,a
	ld d,0
	ld b,1
	xor a
	ret
tf_ffh:
	dec hl
	dec hl
	inc c
	inc c
	jp tn_bad
tf_library:
	ld a,d
	or a
	jp nz,tn_bad
	ld a,e
	jp tnd_symbol

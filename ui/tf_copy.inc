; Sits in the padding of the head of the one byte form block ui_tw4 (ui/jumpblocks.inc).

; tf_copy   in:  HL = source, DE = destination, A = count
;           out: HL and DE after the bytes; keeps BC
;           destroys AF
tf_copy:
	or a
	ret z
	push bc
	ld c,a
	ld b,0
	ldir
	pop bc
	ret

; Sits in the padding of the tail of the two byte form block ui_tv7 (ui/jumpblocks.inc).

; tf_ell   in: B = 1 for an ellipsis, DE = destination; out: DE after it; destroys AF
tf_ell:
	ld a,b
	or a
	ret z
	ld a,TF_ELLIPSIS
	ld (de),a
	inc de
	ret

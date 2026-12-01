; Sits in the padding of the head of the one byte form block ui_tw2 (ui/jumpblocks.inc).
; Holds fold_body and fm_restore.

; in: E = a node, D = 0 clear, 1 set, 2 toggle
fold_body:
	call fm_need
	jp nz,fm_fail
	ld a,d
	cp 3
	ld a,FM_ERR_BAD
	jp nc,fm_fail
	ld a,e
	ld (fv_fn),a
	ld a,d
	ld (fv_fm),a
	ld hl,fold_go
	ld (fv_then),hl
	jp nodes_main

; Destroys AF HL.
fm_restore:
	ld hl,(fv_end)
	ld a,(fv_byte)
	ld (hl),a
	ret

; Sits in the padding of the head of the one byte form block ui_tw2 (ui/jumpblocks.inc). Holds
; drop_body, fm_drop's body, and dr_walk.

drop_body:
	ld hl,(kv_ready)
	ld de,FM_OWNED
	ld (kv_ready),de
	call fm_need
	jp nz,fm_fail
	or a
	sbc hl,de
	ld a,1
	jr nz,dr_walk
	xor a
dr_walk:
	ld (fv_walk),a
	call fm_clear
	ld hl,FM_SYMF
	ld de,FM_SYMF+1
	ld bc,$FF
	ld (hl),b
	ldir
	xor a
	ld b,a
	jp fm_leave

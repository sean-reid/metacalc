; Sits in the padding of the tail of the two byte form block ui_tv6 (ui/jumpblocks.inc).

; out: A = the node count of the selected statement's table, 0 and Z when nothing is selected or the
; table is not built; fv_tcnt holds the count and fv_tb the table's row in FM_FIRST.
; Destroys DE HL.
fo_table:
	ld a,(fv_count)
	or a
	ret z
	ld hl,(fv_hdr)
	ld de,3
	add hl,de
	ld a,(hl)
	or a
	ret z
	ld (fv_tcnt),a
	inc hl
	ld e,(hl)
	inc hl
	ld d,(hl)
	ld hl,FM_FIRST
	add hl,de
	ld (fv_tb),hl
	or a
	ret

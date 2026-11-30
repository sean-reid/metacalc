; Sits in the padding of the tail of the two byte form block ui_tv7 (ui/jumpblocks.inc).

; in: A = a reader status. out: A = the fm status for it. Keeps BC, DE and HL.
fm_reader_status:
	cp LIB_ERR_CLOSED
	jr z,fr_closed
	cp LIB_ERR_INDEX
	jr z,fr_index
	cp LIB_ERR_NONE
	jr z,fr_none
	cp LIB_ERR_GLYPHS
	jr z,fr_font
	ld a,FM_ERR_READ
	ret
fr_closed:
	ld a,FM_ERR_CLOSED
	ret
fr_index:
	ld a,FM_ERR_INDEX
	ret
fr_none:
	ld a,FM_ERR_NO_MAP
	ret
fr_font:
	ld a,FM_ERR_FONT
	ret

; The step after the last run of ui_blit's list, back to the first run's start in the next byte column.
bl_last:
	ld a,l
	ld hl,UI_VARS
	sub (hl)
	ld l,a
	add a,a
	add a,l
	ld l,a
	ld h,0
	add hl,hl
	add hl,hl
	xor a
	sub l
	ld l,a
	ld a,0
	sbc a,h
	ld h,a
	inc hl
	ex de,hl
	ld (hl),e
	inc hl
	ld (hl),d
	ld hl,(ui_kb+1)
	jp bl_modes
bl_last_end:

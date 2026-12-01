; Sits in the padding of the head of the two byte form block ui_tv4 (ui/jumpblocks.inc).

; Drops what is loaded and points fv_hdr at fv_nohdr, a header of zeros, so that a routine that reads
; the selected statement's header finds no node and no flag. Destroys AF HL.
fm_clear:
	ld hl,fv_gen
	inc (hl)
	ld hl,fv_nohdr
	ld (fv_hdr),hl
	xor a
	ld (hl),a
	inc hl
	ld (hl),a
	inc hl
	ld (hl),a
	inc hl
	ld (hl),a
	inc hl
	ld (hl),a
	inc hl
	ld (hl),a
	inc hl
	ld (hl),a
	inc hl
	ld (hl),a
	ld (fv_nhyps),a
	ld (fv_nw),a
	ld (fv_count),a
	ld hl,FM_TREES
	ld (fv_tre),hl
	ld h,a
	ld l,a
	ld (fv_ntok),hl
	ld (fv_nused),hl
	dec a
	ld (fv_last),a
	ld (fv_curn),a
	ld hl,FM_TOKENS
	ld (fv_tokp),hl
	ret

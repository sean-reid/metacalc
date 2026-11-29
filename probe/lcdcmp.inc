; The comparisons of lcdcheck, over the routines of lcdread.inc. The including file defines
; PAT_LCD_ROWS, PAT_LCD_BYTES, SNAP_BYTES, SNAP_LCD and LCD_BUF.

; Contract: IX is a result slot, HL the first of DE bytes to compare with pat(0), pat(1), and so
; on. Fills the slot. Destroys AF BC DE HL.
cmp_pat:
	call slot_clear
cp_loop:
	ld a,(LCD_I)
	call pat
	cp (hl)
	call nz,note_diff
	inc hl
	call step_index
	dec de
	ld a,d
	or e
	jr nz,cp_loop
	ret

; Contract: IX is a result slot. Compares the SNAP_BYTES bytes at SNAP_LCD with those at
; LCD_BUF + PAT_LCD_BYTES, the last rows of the read-back, and fills the slot with rows counted
; from PAT_LCD_ROWS. Destroys AF BC DE HL.
cmp_snap:
	call slot_clear
	ld a,PAT_LCD_ROWS
	ld (LCD_R),a
	ld hl,SNAP_LCD
	ld de,LCD_BUF + PAT_LCD_BYTES
	ld bc,SNAP_BYTES
cs_loop:
	ld a,(de)
	cp (hl)
	call nz,note_diff
	inc hl
	inc de
	call step_index
	dec bc
	ld a,b
	or c
	jr nz,cs_loop
	ret

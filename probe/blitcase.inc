; The cases of blitcheck: the masks, one case run and the comparison of the LCD with what the case
; must have put there. The including file defines the scratch bytes S_CASE, S_MASK, S_BAD, S_PBAD,
; S_T, LCD_STUCK and the result slots at S_RES, LCD_BUF and CASES.

; Contract: A is a case, 0 to CASES - 1. Returns its mask in A. Destroys DE, HL and the flags.
case_mask:
	ld e,a
	ld d,0
	ld hl,masks
	add hl,de
	ld a,(hl)
	ret

; Contract: A is a case. Returns HL at its result slot: RES_LEN bytes, the count of differing bytes
; (word), the pixel row and the byte column of the first one (FFh and FFh when none), the count in
; rows the mask sent (word), the count in rows it did not (word), and the mask. Destroys A, DE and the
; flags.
case_slot:
	ld l,a
	ld h,0
	ld d,h
	ld e,l
	add hl,hl
	add hl,hl
	add hl,hl
	add hl,de
	ld de,S_RES
	add hl,de
	ret

; Contract: interrupts off. Fills the frame with pattern A, sends it whole, reads the LCD back and
; compares it with A in every row, in the result slot S_RES. Destroys AF BC DE HL and IX.
self_check:
	call fill_pattern
	ld a,0FFh
	ld (ui_dirty),a
	call ui_blit
check_blit_done:
	xor a
	ld (S_MASK),a
	ld de,LCD_BUF
	call read_lcd
check_read_done:
	ld ix,S_RES
	jp cmp_mask

; Writes the complement of pat(i) over the frame at UI_FRAME, which differs from pat(i) in every
; byte. Destroys AF BC DE HL.
fill_other:
	call fill_pattern
	ld hl,UI_FRAME
	ld bc,UI_FRAME_SIZE
fo_loop:
	ld a,(hl)
	cpl
	ld (hl),a
	inc hl
	dec bc
	ld a,b
	or c
	jr nz,fo_loop
	ret

; Contract: interrupts off, S_CASE is a case. Fills the frame with pattern A and sends it whole, fills
; it with pattern B, sends the case's mask, reads the LCD back and compares it with B in the text rows
; of the mask and A in the others. Fills the case's result slot and counts the case in S_BAD and S_PBAD
; when it differs. After each blit it makes one status wait, bounded as ui_blit's, and returns at once
; with LCD_STUCK set when that ran out of polls. Destroys AF BC DE HL and IX.
run_case:
	ld a,(S_CASE)
	call case_mask
	ld (S_MASK),a
	call fill_pattern
	ld a,0FFh
	ld (ui_dirty),a
blit_a_start:
	call ui_blit
	call lcd_wait
	ld a,(LCD_STUCK)
	or a
	ret nz
blit_a_done:
	call fill_other
	ld a,(S_MASK)
	ld (ui_dirty),a
blit_b_start:
	call ui_blit
blit_b_done:
	call lcd_wait
	ld a,(LCD_STUCK)
	or a
	ret nz
read_start:
	ld de,LCD_BUF
	call read_lcd
read_done:
	ld a,(S_CASE)
	call case_slot
	push hl
	pop ix
	ld a,(S_MASK)
	ld (ix+8),a
	call cmp_mask
	ld a,(ix+0)
	or (ix+1)
	ret z
	ld hl,S_BAD
	inc (hl)
	ld hl,S_PBAD
	inc (hl)
	ret

; Contract: IX is a result slot. Compares the 768 bytes at LCD_BUF with pat(i), complemented in the rows of S_MASK, and fills the
; slot. Destroys AF BC DE HL.
cmp_mask:
	call slot_clear
	xor a
	ld (ix+4),a
	ld (ix+5),a
	ld (ix+6),a
	ld (ix+7),a
	ld hl,LCD_BUF
	ld de,UI_FRAME_SIZE
cm_loop:
	ld a,(LCD_I)
	call pat
	ld (S_T),a
	call row_sent
	ld c,a
	ld a,(S_T)
	xor c
	cp (hl)
	call nz,cm_note
	inc hl
	call step_index
	dec de
	ld a,d
	or e
	jr nz,cm_loop
	ret

; Contract: LCD_R is a pixel row. Returns FFh in A when its text row is in S_MASK, else 0. Destroys B
; and the flags.
row_sent:
	ld a,(LCD_R)
	rrca
	rrca
	rrca
	and 7
	inc a
	ld b,a
	ld a,(S_MASK)
rs_bit:
	rrca
	djnz rs_bit
	sbc a,a
	ret

; Contract: C is FFh for a byte of a row the mask sent, 0 for one it did not. Counts one difference
; at LCD_R and LCD_C, and in the slot's count for that kind of row. Preserves HL, DE and BC.
cm_note:
	call note_diff
	ld a,c
	or a
	jr nz,cn_sent
	inc (ix+6)
	ret nz
	inc (ix+7)
	ret
cn_sent:
	inc (ix+4)
	ret nz
	inc (ix+5)
	ret

masks:
	.db 0FFh, 00h, 01h, 08h, 80h, 06h, 81h, 55h, 0AAh, 7Fh, 0FEh, 0Ch, 24h

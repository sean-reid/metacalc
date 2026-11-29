; The text calls lcdcheck and blitcheck share. putchar is the one call of _PutC.

; Contract: A is one character.
putchar:
	bcall(_PutC)
	ret

; Contract: A is the row; the cursor goes to its first column.
at_row:
	ld (curRow),a
	xor a
	ld (curCol),a
	ret

; Contract: HL is a counter word's address. Returns the word in HL.
load_word:
	ld e,(hl)
	inc hl
	ld d,(hl)
	ex de,hl
	ret

; The screens of blitcheck. The including file defines S_PASS, S_FIRST, S_LINES, S_LINE, S_PTR, S_BAD,
; S_RES, CASES, VERSION and the scratch of printnum.inc, and includes lcdtext.inc.

#define PAGE_LINES 8

; Contract: S_FIRST is the first case and S_LINES the number of lines. Clears the screen and prints
; one line a case in rows 0 up, from the results of the pass in S_PASS. The OS's text calls may
; destroy every register but IY, so each line is read from scratch.
show_page:
	bcall(_ClrLCDFull)
	xor a
	ld (S_LINE),a
sp_next:
	ld a,(S_LINE)
	call at_row
	call put_case
	ld a,(S_LINE)
	inc a
	ld (S_LINE),a
	ld hl,S_LINES
	cp (hl)
	jr nz,sp_next
	ret

; Prints the line of case S_FIRST + S_LINE: the speed (6 or F), the mask in hex, the count of
; differing bytes, the count in rows the mask sent and the count in rows it did not.
put_case:
	ld a,(S_PASS)
	or a
	ld a,'6'
	jr z,pc_speed
	ld a,'F'
pc_speed:
	call putchar
	ld a,' '
	call putchar
	ld a,(S_LINE)
	ld hl,S_FIRST
	add a,(hl)
	call case_slot
	ld (S_PTR),hl
	ld de,8
	add hl,de
	ld a,(hl)
	call hexbyte
	ld hl,0
	call pc_word
	ld hl,4
	call pc_word
	ld hl,6
	jp pc_word

; Contract: HL is an offset in the slot at S_PTR. Prints a space and the word there as three digits.
pc_word:
	ld de,(S_PTR)
	add hl,de
	ld (S_TMP2),hl
	ld a,' '
	call putchar
	ld hl,(S_TMP2)
	call load_word
	jp putdec3

; The two screens of a pass, each ended by any key (the first has no room to say so), from the results in S_RES. The second names the
; columns and the speed letters, and after the last pass says how many cases differed.
show_pass:
	xor a
	ld (S_FIRST),a
	ld a,PAGE_LINES
	ld (S_LINES),a
	call show_page
	call wait_key
	ld a,PAGE_LINES
	ld (S_FIRST),a
	ld a,CASES - PAGE_LINES
	ld (S_LINES),a
	call show_page
	ld a,5
	ld hl,txt_head
	call put_row
	ld a,6
	ld hl,txt_legend
	call put_row
	ld a,7
	call at_row
	ld a,(S_PASS)
	cp 1
	jr z,sp_last
	ld hl,txt_any
	call putstr
	jp wait_key
sp_last:
	ld a,(S_BAD)
	or a
	ld hl,txt_all
	jr z,sp_total
	ld hl,txt_diff
sp_total:
	call putstr
	ld a,(S_BAD)
	ld l,a
	ld h,0
	call putdec3
	ld a,' '
	call putchar
	ld hl,txt_any
	call putstr
	jp wait_key

; Contract: A is a row and HL a string. Prints the string at the row's first column.
put_row:
	push hl
	call at_row
	pop hl
	jp putstr

; The first screen when the read-back of a full blit differs from what was sent: the count of
; differing bytes, and that the read-back cannot be trusted. Ends by any key.
show_untrusted:
	bcall(_ClrLCDFull)
	xor a
	ld hl,txt_title
	call put_row
	ld a,1
	ld hl,txt_u1
	call put_row
	ld a,2
	ld hl,txt_u2
	call put_row
	ld a,3
	call at_row
	ld hl,txt_u3
	call putstr
	ld hl,(S_RES)
	call putdec3
	ld hl,txt_bytes
	call putstr
	ld a,4
	ld hl,txt_u4
	call put_row
	ld a,5
	ld hl,txt_u5
	call put_row
	ld a,6
	ld hl,txt_u6
	call put_row
	ld a,7
	ld hl,txt_any
	jp put_row

#include "printnum.inc"

txt_title:
	.db "blitchck v", '0' + VERSION, 0
txt_u1:
	.db "full blit of A", 0
txt_u2:
	.db "reads back off", 0
txt_u3:
	.db "in ", 0
txt_bytes:
	.db " bytes", 0
txt_u4:
	.db "read-back cannot", 0
txt_u5:
	.db "be trusted here", 0
txt_u6:
	.db "stopped", 0
txt_any:
	.db "any key", 0
txt_head:
	.db "S mk tot snt lft", 0
txt_legend:
	.db "F is 15MHz", 0
txt_all:
	.db "all ", 0
txt_diff:
	.db "diff ", 0

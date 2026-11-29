; The screens of blitcheck. The including file defines the scratch bytes S_PASS, S_CASE, S_FIRST,
; S_LINES, S_LINE, S_DI, S_PTR, S_TMP2, S_T, S_BAD, S_PBAD, S_SKIPS and S_PSTAT, the result slots at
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

; Prints the speed of the pass in S_PASS, 6 or F, and a space.
put_speed:
	ld a,(S_PASS)
	or a
	ld a,'6'
	jr z,ps_letter
	ld a,'F'
ps_letter:
	call putchar
	ld a,' '
	jp putchar

; Prints the line of case S_FIRST + S_LINE: the speed, the mask in hex, the count of differing
; bytes, the count in rows the mask sent and the count in rows it did not.
put_case:
	call put_speed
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

; The screens of a pass, from the results in S_RES, each ended by any key (the first has no room to
; say so): the two pages of cases, then the cases that differed when any did.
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
	call any_key
	ld a,(S_PBAD)
	or a
	ret z
	jp show_diffs

; Prints "any key" on row 7 and waits for a key.
any_key:
	ld a,7
	ld hl,txt_any
	call put_row
	jp wait_key

; Contract: A is a row and HL a string. Prints the string at the row's first column.
put_row:
	push hl
	call at_row
	pop hl
	jp putstr

; One line for each case of the pass in S_PASS with a difference, seven to a screen, each the speed,
; the mask, and the pixel row and byte column of its first differing byte.
show_diffs:
	xor a
	ld (S_DI),a
	call sd_clear
sd_scan:
	ld a,(S_DI)
	cp CASES
	jr z,any_key
	call case_slot
	ld (S_PTR),hl
	ld a,(S_DI)
	inc a
	ld (S_DI),a
	ld hl,(S_PTR)
	ld a,(hl)
	inc hl
	or (hl)
	jr z,sd_scan
	ld a,(S_LINE)
	cp 7
	call z,sd_flip
	ld a,(S_LINE)
	call at_row
	call put_diff
	ld hl,S_LINE
	inc (hl)
	jr sd_scan

sd_flip:
	call any_key
sd_clear:
	bcall(_ClrLCDFull)
	xor a
	ld (S_LINE),a
	ret

; Prints the speed, the mask, "r" and the row, "c" and the column of the case slot at S_PTR.
put_diff:
	call put_speed
	ld hl,(S_PTR)
	ld de,8
	add hl,de
	ld a,(hl)
	call hexbyte
	ld hl,txt_r
	call putstr
	ld hl,(S_PTR)
	inc hl
	inc hl
	ld l,(hl)
	ld h,0
	call putdec3
	ld hl,txt_c
	call putstr
	ld hl,(S_PTR)
	inc hl
	inc hl
	inc hl
	ld l,(hl)
	ld h,0
	jp putdec3

; Prints the speed of the pass in S_PASS as text.
put_speed_text:
	ld a,(S_PASS)
	or a
	ld hl,txt_6
	jp z,putstr
	ld hl,txt_15
	jp putstr

; The screen when the LCD stopped answering: the speed, and the case of S_CASE, or the self-check
; when that is FFh. Ends by any key.
show_stuck:
	bcall(_ClrLCDFull)
	xor a
	ld hl,txt_title
	call put_row
	ld a,1
	ld hl,txt_s1
	call put_row
	ld a,2
	ld hl,txt_s2
	call put_row
	ld a,3
	call at_row
	call put_speed_text
	ld a,4
	call at_row
	ld a,(S_CASE)
	cp 0FFh
	jr nz,ss_case
	ld hl,txt_s3
	call putstr
	jr ss_end
ss_case:
	ld hl,txt_s4
	call putstr
	ld a,(S_CASE)
	ld l,a
	ld h,0
	call putdec3
	ld a,5
	ld hl,txt_s5
	call put_row
	ld a,(S_CASE)
	call case_mask
	call hexbyte
ss_end:
	ld a,6
	ld hl,txt_s6
	call put_row
	jp any_key

; The first screen when the read-back of a full blit differs from what was sent, at the speed of
; the pass in S_PASS: the count of differing bytes, and that the pass is skipped. Ends by any key.
show_untrusted:
	bcall(_ClrLCDFull)
	xor a
	ld hl,txt_title
	call put_row
	ld a,1
	call at_row
	ld hl,txt_at
	call putstr
	call put_speed_text
	ld a,2
	ld hl,txt_u1
	call put_row
	ld a,3
	ld hl,txt_u2
	call put_row
	ld a,4
	call at_row
	ld hl,txt_u3
	call putstr
	ld hl,(S_RES)
	call putdec3
	ld hl,txt_bytes
	call putstr
	ld a,5
	ld hl,txt_u4
	call put_row
	ld a,6
	ld hl,txt_u5
	call put_row
	jp any_key

; The last screen: each pass's status, then on row 6 a total, "all 000" when no case differed and no
; pass was skipped, "diff" and the number of cases that did, "skip" and the number of passes skipped,
; or both ("skip 001 bad 002") when both are non-zero, and "any key" on row 7.
show_final:
	bcall(_ClrLCDFull)
	xor a
	ld hl,txt_title
	call put_row
	ld a,1
	call at_row
	ld hl,txt_6
	call putstr
	ld a,(S_PSTAT)
	call put_status
	ld a,2
	call at_row
	ld hl,txt_15
	call putstr
	ld a,(S_PSTAT + 1)
	call put_status
	ld a,6
	call at_row
	call put_total
	jp any_key

put_total:
	ld a,(S_SKIPS)
	or a
	jr z,pt_noskip
	ld hl,txt_skip
	call putstr
	ld a,(S_SKIPS)
	call put_count
	ld a,(S_BAD)
	or a
	ret z
	ld a,' '
	call putchar
	ld hl,txt_bad
	call putstr
	ld a,(S_BAD)
	jp put_count
pt_noskip:
	ld hl,txt_all
	ld a,(S_BAD)
	or a
	jr z,pt_put
	ld hl,txt_diff
pt_put:
	call putstr
	ld a,(S_BAD)

; Contract: A is a count. Prints it as three digits.
put_count:
	ld l,a
	ld h,0
	jp putdec3

; Contract: A is a pass's status, FFh for skipped. Prints a space and the status.
put_status:
	ld (S_T),a
	ld a,' '
	call putchar
	ld a,(S_T)
	cp 0FFh
	ld hl,txt_skipped
	jp z,putstr
	ld hl,txt_bad
	call putstr
	ld a,(S_T)
	ld l,a
	ld h,0
	jp putdec3

#include "printnum.inc"

txt_title:
	.db "blitchck v", '0' + VERSION, 0
txt_at:
	.db "at ", 0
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
	.db "be trusted: skip", 0
txt_s1:
	.db "LCD stopped", 0
txt_s2:
	.db "answering at", 0
txt_s3:
	.db "in self-check", 0
txt_s4:
	.db "in case ", 0
txt_s5:
	.db "mask ", 0
txt_s6:
	.db "run stopped", 0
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
txt_skip:
	.db "skip ", 0
txt_skipped:
	.db "skipped", 0
txt_bad:
	.db "bad ", 0
txt_6:
	.db "6MHz", 0
txt_15:
	.db "15MHz", 0
txt_r:
	.db " r", 0
txt_c:
	.db " c", 0

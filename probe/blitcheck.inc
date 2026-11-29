; The partial blit probe. One question, answered on the calculator's screen: after ui_blit
; (ui/blit.inc, the app's own, assembled in) sends only some text rows, does the LCD hold exactly
; what a full blit would have put there?
;
; A case fills the frame at UI_FRAME with pattern A, sends the full mask FFh, fills the frame with
; pattern B, sets ui_dirty to the case's mask and calls ui_blit, then reads the whole LCD back
; through the driver (read_lcd in lcdread.inc, the routine lcdcheck uses: for each byte column the
; commands 20h + column and 80h, a dummy read, then 64 reads, each after a wait) and compares every
; byte with B in the text rows of the mask and A in the others. A is pat(i) (lcdread.inc), B is its
; complement, so they differ in every byte. The cases are 13 masks, at 6 MHz and again at 15:
; rows 0, 3 and 7, rows 1 and 2, rows 0 and 7, 55h, AAh, 7Fh, FEh, FFh (the control, which must read
; back all B), 00h (nothing sent, all A), rows 2 and 3 (a highlight moving down a row) and 7Fh again
; (a scroll by one: the title row and rows 1 to 6).
;
; Before the passes a self-check reads back a full blit of A at the speed found: when it is not A in
; every byte the probe says its read-back cannot be trusted and stops after a key.
;
; Each case fills a result slot of nine bytes: the count of bytes that differ (word), the pixel row
; and byte column, 0 to 11, of the first one in row-major order (FFh and FFh when none), the count
; in text rows the mask sent (word), the count in rows it did not (word), and the mask. The row and
; column are kept, not shown: a line has room for the mask and three counts.
;
; Screens: for each speed, a first screen of eight lines and a second of five, each ended by any
; key (ON is not a key); the first has no room to say so. A line is the speed (6, or F for 15 MHz),
; the mask in hex, then three counts of three digits: the bytes that differ, those in rows that
; should have been sent, those in rows that should have been left. The second screen adds the
; columns' names, what F means and "any key"; after the 15 MHz pass its last line is "all 000"
; when no case differed in either pass, or "diff" and the number of cases that did, then "any key".
; CLEAR at any wait leaves the probe.
;
; Safety. Every wait is bounded as ui_blit's: UI_BUSY_LIMIT polls of the busy flag, then the write
; is made anyway. The probe writes only what ui_blit writes to the LCD (port 10h: 01h, 05h,
; 20h + column and 80h + 8 * row; port 11h: data) and its read-back's (the same commands, polls
; of port 10h and reads of port 11h), and port 20h for the speed, which it also reads once at the
; start. It writes no contrast, bank or flash. The speed found is masked to its low bit. A pass
; sets its speed with interrupts off, runs every case with them off and puts the speed found back
; with them off; the OS's calls run only at the speed found, and interrupts are on at every wait.
; The probe's own code does not use the shadow registers, nor do ui_blit and the read-back. The exit
; sets graphDraw, as the app does because it writes plotSScreen, and goes to the home screen
; through _JForceCmdNoChar after EI; it is the only exit, CLEAR's too.
;
; Memory: scratch in appData, S_SIZE bytes from S_BASE, derived from the symbols and checked in RAM_WITHIN
; against appData; the read-back in appBackUpScreen; the frame in plotSScreen and ui_blit's variables
; and list in saveSScreen, as in the app. The OS's text calls write textShadow, curRow and curCol.
; All are left as last written. Nothing is kept in a register across a call that may destroy it.

VERSION      = 1
CASES        = 13
RES_LEN      = 9
LCD_BUF      = appBackUpScreen
S_BASE       = appData
S_SPEED0     = S_BASE
S_PASS       = S_BASE + 1
S_WAITS      = S_BASE + 2
S_CASE       = S_BASE + 3
S_MASK       = S_BASE + 4
S_BAD        = S_BASE + 5
S_T          = S_BASE + 6
S_FIRST      = S_BASE + 7
S_LINES      = S_BASE + 8
S_LINE       = S_BASE + 9
LCD_I        = S_BASE + 10
LCD_IFF      = S_BASE + 11
LCD_PTR      = S_BASE + 12
LCD_COL      = S_BASE + 14
LCD_R        = S_BASE + 15
LCD_C        = S_BASE + 16
P_TMP        = S_BASE + 17
P_TMP2       = S_BASE + 19
P_STR        = S_BASE + 20
S_PTR        = S_BASE + 22
S_TMP2       = S_BASE + 24
S_RES        = S_BASE + 26
S_END        = S_RES + (CASES * RES_LEN)
S_SIZE       = S_END - S_BASE
A_END        = appData + APP_DATA_SIZE
B_END        = appBackUpScreen + UI_FRAME_SIZE

#if (S_RES < (S_TMP2 + 2)) || (S_RES > (S_TMP2 + 2))
 .error "the results must follow the last scratch variable"
#endif
#if (S_SIZE < ((S_RES - S_BASE) + (CASES * RES_LEN))) || (S_SIZE > ((S_RES - S_BASE) + (CASES * RES_LEN)))
 .error "S_SIZE must be the scratch variables and the results"
#endif

RAM_WITHIN(S_BASE, S_SIZE, appData, A_END, "blitcheck's scratch runs past appData")
RAM_WITHIN(LCD_BUF, UI_FRAME_SIZE, appBackUpScreen, B_END, "blitcheck's read-back runs past appBackUpScreen")
RAM_DISJOINT(S_BASE, S_SIZE, UI_VARS, UI_VARS_SIZE, "blitcheck's scratch overlaps UI_VARS")
RAM_DISJOINT(S_BASE, S_SIZE, UI_FRAME, UI_FRAME_SIZE, "blitcheck's scratch overlaps UI_FRAME")
RAM_DISJOINT(S_BASE, S_SIZE, LCD_BUF, UI_FRAME_SIZE, "blitcheck's scratch overlaps its read-back")
RAM_DISJOINT(LCD_BUF, UI_FRAME_SIZE, UI_VARS, UI_VARS_SIZE, "blitcheck's read-back overlaps UI_VARS")
RAM_DISJOINT(LCD_BUF, UI_FRAME_SIZE, UI_FRAME, UI_FRAME_SIZE, "blitcheck's read-back overlaps UI_FRAME")

; Contract: entered with interrupts on, at the speed the OS runs apps at.
probe_start:
	ei
	ld hl,S_BASE
	ld de,S_BASE + 1
	ld bc,S_SIZE - 1
	ld (hl),0
	ldir
	in a,(20h)
speed_found:
	and 1
	ld (S_SPEED0),a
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
	call cmp_mask
	ld hl,(S_RES)
	ld a,h
	or l
	jr z,pass_loop
	call show_untrusted
	call wait_key
	jp leave
pass_loop:
	xor a
	ld (S_CASE),a
	di
	ld a,(S_PASS)
	call set_speed
case_loop:
	call run_case
	ld a,(S_CASE)
	inc a
	ld (S_CASE),a
	cp CASES
	jr nz,case_loop
pass_cases_done:
	ld a,(S_SPEED0)
	call set_speed
	ei
	call show_pass
	ld a,(S_PASS)
	inc a
	ld (S_PASS),a
	cp 2
	jr nz,pass_loop
leave:
	set graphDraw,(iy + graphFlags)
	ei
leave_go:
	bjump(_JForceCmdNoChar)

#include "lcdsys.inc"
#include "onbreak.inc"
#include "lcdread.inc"
#include "blitcase.inc"
#include "blitscreen.inc"
#include "lcdtext.inc"

#include "ui/blit.inc"
#include "ui/bllist.inc"
#include "ui/bllast.inc"

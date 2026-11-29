; The partial blit probe. One question, answered on the calculator's screen: after ui_blit
; (ui/blit.inc, the app's own, assembled in) sends only some text rows, does the LCD hold exactly
; what a full blit would have put there?
;
; A case fills the frame at UI_FRAME with pattern A, sends the full mask FFh, fills the frame with
; pattern B, sets ui_dirty to the case's mask and calls ui_blit, then reads the whole LCD back
; through the driver (read_lcd in lcdread.inc, the routine lcdcheck uses: for each byte column the
; commands 20h + column and 80h, a dummy read, then 64 reads, each after a wait) and compares every
; byte with B in the text rows of the mask and A in the others. A is pat(i) (lcdread.inc), B is its
; complement, so they differ in every byte. The cases are 13 masks, at 6 MHz and again at 15, in
; this order: FFh and 00h first, which are the controls (FFh must read back all B, 00h, which sends
; nothing, all A), then rows 0, 3 and 7, rows 1 and 2, rows 0 and 7, 55h, AAh, 7Fh (a scroll by
; one redraws the title row and the six body rows), FEh, rows 2 and 3 (a highlight moving down a
; row) and rows 2 and 5 (a cursor moving across two rows that are not adjacent).
;
; Each pass begins with a self-check at its own speed: a full blit of A read back must be A in every
; byte. When it is not, the probe says which speed's read-back cannot be trusted, skips that pass's
; cases, and runs the other pass.
;
; Each case fills a result slot of nine bytes: the count of bytes that differ (word), the pixel row
; and byte column, 0 to 11, of the first one in row-major order (FFh and FFh when none), the count
; in text rows the mask sent (word), the count in rows it did not (word), and the mask.
;
; Screens, each ended by any key (ON is not a key); the first of a pass has no room to say so.
; For each pass that was not skipped: a first screen of eight lines and a second of five. A line
; is the speed (6, or F for 15 MHz), the mask in hex, then three counts of three digits: the bytes
; that differ, those in rows that should have been sent, those in rows that should have been left.
; The second screen adds the columns' names, what F means and "any key". When any case of the pass
; differed, screens follow with a line for each differing case, seven to a screen: the speed, the
; mask, and the pixel row and byte column of its first differing byte. A last screen gives each
; pass's number of differing cases or "skipped", then on row 6 "all 000" when no case differed in
; either pass and none was skipped, "diff" and the number of cases that did, "skip" and the number of
; passes skipped, or "skip 001 bad 002" when both are non-zero, and "any key" on row 7.
; CLEAR at any wait leaves the probe.
;
; A stuck controller: lcd_wait sets LCD_STUCK when a wait runs out of polls. ui_blit's own waits do
; not, so a case makes one status wait of its own after each of its two blits, and its read-back
; waits too. A case whose blit gave up on a wait but whose read-back answered is shown as a plain
; difference, not as stopped answering. After each self-check and each case the probe tests
; LCD_STUCK; when it is set the speed is put back, interrupts come on and a screen says the LCD
; stopped answering, at which speed and in which case (or the self-check), and any key leaves.
; With interrupts off the longest span, measured in the stub over every case and every
; point at which the controller can stick, is 21.9 million T-states, 3.7 s at 6 MHz: the last case
; with the controller stuck from the start of its read-back. A self-check that never clears takes
; 18.2 million in the 6 MHz pass and 19.9 million in the 15 MHz pass, 1.3 s.
;
; Safety. Every wait is bounded as ui_blit's: UI_BUSY_LIMIT polls of the busy flag, then the write
; is made anyway. The probe writes only what ui_blit writes to the LCD (port 10h: 01h, 05h,
; 20h + column and 80h + 8 * row; port 11h: data) and its read-back's (the same commands, polls
; of port 10h and reads of port 11h), and port 20h for the speed, which it also reads once at the
; start. It writes no contrast, bank or flash. The speed found is masked to its low bit. A pass
; sets its speed with interrupts off, runs its self-check and every case with them off and puts the
; speed found back with them off; the OS's calls run only at the speed found, and interrupts are on
; at every wait. The probe's own code does not use the shadow registers, nor do ui_blit and the
; read-back. The exit sets graphDraw, as the app does because it writes plotSScreen, and goes to
; the home screen through _JForceCmdNoChar after EI; it is the only exit, CLEAR's too.
;
; Memory: scratch in appData, S_SIZE bytes from S_BASE, derived from the symbols and checked in RAM_WITHIN
; against appData; the read-back in appBackUpScreen; the frame in plotSScreen and ui_blit's variables
; and list in saveSScreen, as in the app. The OS's text calls write textShadow, curRow and curCol.
; All are left as last written. Nothing is kept in a register across a call that may destroy it.

VERSION      = 1
CASES        = 13
RES_LEN      = 9
#define TRACK_STUCK
#include "lcdram.inc"
LCD_BUF      = appBackUpScreen
S_BASE       = appData
S_SPEED0     = S_BASE
S_PASS       = S_BASE + 1
S_WAITS      = S_BASE + 2
S_CASE       = S_BASE + 3
S_MASK       = S_BASE + 4
S_BAD        = S_BASE + 5
S_PBAD       = S_BASE + 6
S_SKIPS      = S_BASE + 7
S_T          = S_BASE + 8
S_FIRST      = S_BASE + 9
S_LINES      = S_BASE + 10
S_LINE       = S_BASE + 11
LCD_STUCK    = S_BASE + 12
S_DI         = S_BASE + 13
S_PSTAT      = S_BASE + 14
LCD_I        = S_BASE + 16
LCD_IFF      = S_BASE + 17
LCD_PTR      = S_BASE + 18
LCD_COL      = S_BASE + 20
LCD_R        = S_BASE + 21
LCD_C        = S_BASE + 22
P_TMP        = S_BASE + 23
P_TMP2       = S_BASE + 25
P_STR        = S_BASE + 26
S_PTR        = S_BASE + 28
S_TMP2       = S_BASE + 30
S_RES        = S_BASE + 32
S_END        = S_RES + (CASES * RES_LEN)
S_SIZE       = S_END - S_BASE
A_END        = appData + APP_DATA_SIZE
B_END        = appBackUpScreen + APP_BACKUP_SIZE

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
pass_loop:
	xor a
	ld (S_PBAD),a
	di
pass_start:
	ld a,(S_PASS)
	call set_speed
	ld a,0FFh
	ld (S_CASE),a
	call self_check
	ld a,(LCD_STUCK)
	or a
	jp nz,stuck_stop
	ld hl,(S_RES)
	ld a,h
	or l
	jr z,trusted
	ld a,(S_SPEED0)
	call set_speed
	ei
	ld hl,S_SKIPS
	inc (hl)
	ld a,0FFh
	call store_pstat
	call show_untrusted
	jr pass_next
trusted:
	xor a
	ld (S_CASE),a
case_loop:
	call run_case
	ld a,(LCD_STUCK)
	or a
	jp nz,stuck_stop
	ld a,(S_CASE)
	inc a
	ld (S_CASE),a
	cp CASES
	jr nz,case_loop
pass_cases_done:
	ld a,(S_SPEED0)
	call set_speed
	ei
	ld a,(S_PBAD)
	call store_pstat
	call show_pass
pass_next:
	ld a,(S_PASS)
	inc a
	ld (S_PASS),a
	cp 2
	jr nz,pass_loop
	call show_final
leave:
	set graphDraw,(iy + graphFlags)
	ei
leave_go:
	bjump(_JForceCmdNoChar)

; Contract: A is the status of the pass in S_PASS: the number of cases that differed, or FFh for a pass
; skipped. Stores it in S_PSTAT. Interrupts as the caller has them. Destroys AF, C, DE and HL.
store_pstat:
	ld c,a
	ld a,(S_PASS)
	ld e,a
	ld d,0
	ld hl,S_PSTAT
	add hl,de
	ld (hl),c
	ret

stuck_stop:
	ld a,(S_SPEED0)
	call set_speed
	ei
	call show_stuck
	jp leave

#include "lcdsys.inc"
#include "onbreak.inc"
#include "lcdread.inc"
#include "blitcase.inc"
#include "blitscreen.inc"
#include "lcdtext.inc"

#include "ui/blit.inc"
#include "ui/bllist.inc"
#include "ui/bllast.inc"

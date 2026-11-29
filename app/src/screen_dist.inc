; Kind 9, the Dist screen as Dist in crates/mcui/src/screens/dist.rs draws it: the label on the left of the title bar and "dv N"
; on the right, N being the assertion's disjoint pair count in decimal, the pairs "x,y" set in the math font and wrapped over
; six rows, "none" centred on row 3 when there is no pair, and five blank keys. UP and DOWN move the first row shown by one,
; CLEAR goes back to the theorem screen or the too large screen that F2 pushed it from (theorem_key in screen_theorem_key.inc,
; theorem_push_kind in screen_theorem.inc). Every other key stays.
;
; The pairs are the record's first list, which lib.z80 describes as lr_dnpairs and lr_dpairs: two symbol ids a pair, the
; variables the statement itself requires, which is Lib::dist's list for the model. The second list of a theorem, the pairs of
; its dummy variables, is not shown. mcpack stores each pair with the lower id first and the list sorted by id (mm/parse.rs),
; and the screen shows them in that order, which is not the order of their tokens' text.
;
; Frame: byte 1 the stage, bytes 2 and 3 the assertion as the theorem screen's frame holds them, bytes 4 and 5 the first row
; shown. The first row is two bytes: a row holds a pair at least and the pair count is 16 bits, so the rows can pass 255.
;
; Layout, as place in crates/mcglyph/src/layout.rs lays the model's pairs out. A pair is its first token, a comma and its second
; token, a column between each, so it is the width of the three plus 2 columns. The first pair starts row 0 at x 0. A later pair
; goes 3 columns after the width of the row it follows when that width plus 3 plus its own is at most DIST_WIDTH, 94, else it
; starts the next row at x 0; a pair wider than the row sits alone. A token is drawn at 1 column (MARGIN) plus its x on text row
; 1 + r, r being its row less the first row shown, for the six rows from the first. A token's glyph codes and width come from
; the reader's glyph map: far_lib_glyph writes the codes to FM_SCRATCH and far_ui_text_width measures them, as fm measures a
; token (lt_measure in fm/statement.inc). Placing a pair takes two of each. Drawing one takes two more far_lib_glyph and three
; far_ui_text: the first token, the comma one column after it and the second token one column after the comma. fm's tables are
; in bank C inside fm's own sessions and no fm routine returns a symbol's codes, so the screen calls nothing of fm, closes
; nothing and leaves selected and loaded what the theorem screen had: CLEAR runs the theorem screen's enter, which loads the
; assertion and fits it again.
;
; The pairs are read DIST_RUN, 16, at a time with far_lib_read into DV_BUF, and the screen keeps no table of them: dist_walk
; places each pair as it is read. dist_enter walks every pair once with nothing drawn to count the rows, DV_ROWS, which the key
; needs to know the last first row, the rows less 6 and 0 for fewer. dist_draw walks again, skips the pairs of the rows above
; the first shown, draws the six rows and stops at the first pair of the row after them, whose widths it has read.
; The pointer to the next pair is 24 bits, and dist_next carries into its high byte. A packed library never crosses there:
; mcpack keeps every record, at most CHUNK, 16,384 bytes, between two consecutive multiples of 4000h, and 10000h is one, so no
; pair list
; straddles it; dist_straddle.rs moves a record by hand to test the carry.
;
; Derived state, in APP_TEXT from DV_ASSERT to DV_VARS_END, rebuilt by every enter and every draw: DV_ASSERT the assertion,
; DV_NPAIRS its pair count, DV_ROWS the rows (dist_enter only), DV_TOP the first row shown (dist_draw), DV_MODE 0 to count or 1
; to draw, DV_ST the status of dist_open in the draw, DV_ROW the row the walk is on, FFFFh before the first pair, DV_LW the
; width of that row, DV_LEFT the pairs not yet read, DV_PTR the library offset of the next, DV_BUFN the pairs in DV_BUF not yet
; taken and DV_BUFP the next of them, DV_WC the comma's width, DV_WA the first token's width, DV_X the pair's x without
; MARGIN until dist_ink has drawn its first token and the comma, then the pixel column, MARGIN included, the second token is
; drawn at, DV_IDA and DV_IDB its symbols, DV_TR its text row, DV_COMMA the
; comma's glyph code and a 0, DV_RIGHT the title's right text and DV_CUT its left text cut to the room, DV_BUF the run of pairs.
; DV_LABEL, the label before it is cut, is in FM_SCRATCH + 64, and every glyph read and its terminating 0 are in FM_SCRATCH from
; its start, as are the label's characters while list_label_text reads them; dist_watch.rs asserts that nothing else of
; FM_SCRATCH and no byte of APP_TEXT outside DV_ASSERT to DV_VARS_END is written. FM_SCRATCH holds nothing between calls.
; What else writes APP_TEXT while the screen is open or covered: the OS's overwrite of saveSScreen at an auto power
; down, which takes APP_TEXT, and a notice above the screen, which only the error notice can be, pushed when an enter of
; this screen fails after a power down or a pop, and which writes its own title; every one of them ends in the enter of
; this screen, which derives DV_ROWS again, so the key never reads a lost count. The first row lives in the frame and
; survives both. The key writes bytes 4 and 5 of the frame and nothing else, and writes nothing when it
; answers SCR_STAY. Bank B regions written, asserted by dist_watch.rs from the label file: dist_enter writes DV_ASSERT to
; DV_VARS_END, FM_SCRATCH, and through its calls LIB_STATE and FAR_VARS; dist_draw writes the same and APP_STAGE (the block and
; its tag), UI_FRAME and UI_VARS through the canvas; dist_key writes the frame's bytes 4 and 5 and nothing else.
;
; Registers: each routine below may destroy AF BC DE HL and IX.
; dist_enter   in: HL = the frame. Counts the rows. out: A = the reader's status, 0 for good, with Z as A: far_lib_record's from
;              dist_open, far_lib_read's from dist_next, far_lib_glyph's from dist_token. A status makes the shell push the
;              error notice.
; dist_key     in: A = the key, HL = the frame. out: A = SCR_POP for CLEAR; SCR_REDRAW for DOWN when the first row is under
;              DV_ROWS less 6, which is 0 for six rows or fewer, and for UP when it is not 0, with the new first row written to
;              the frame; else SCR_STAY with nothing written.
; dist_draw    in: HL = the frame. Draws the title, the rows or "none", and the keys. The draw has no way to answer and nothing
;              reports its refusals: a refusal of far_lib_record leaves the right of the title empty and draws no row and no
;              "none", a refusal of far_lib_label an empty label, a refusal of far_lib_read or far_lib_glyph stops the walk
;              with the pairs before the pair it was reading, placing or drawing drawn and that pair not, but for a refused
;              second token while that pair is drawn, which leaves its first token and the comma drawn. Only a refusal in the
;              enter pushes the error notice; dist_key calls nothing, so it is never refused.
; Flags: undefined on return but for dist_enter's Z, which is the status in A. After CLEAR the theorem screen's enter finds in
; FM_SCRATCH the codes of the last token this screen read, or its label, and reads none of them: FM_SCRATCH holds nothing
; between calls, and the enter writes TV_LABEL and every buffer it reads before it reads them.
; Interrupts and speed: every routine returns with both as at the call, and the screen writes no port 20h and executes no DI.
; The reader's calls and far_ui_clear turn interrupts off for their own length and give the caller's state back; the blit
; is the shell's call, not this screen's.
; Stack, in bytes written below the stack pointer at the entry, the caller's return address counted, with interrupts masked,
; measured and asserted exactly in dist_depth.rs on the stub OS and in dist_real.rs on the reference OS, at both speeds:
; dist_key 2 on every path; dist_enter 22, which holds whether the reader's descriptor already describes the assertion, as the
; theorem's enter leaves it, or is cold, lr_dn at FFFFh as after a failed far_lib_record, and 12 for an assertion with no
; pair; dist_draw 26, warm or cold; the F2 that pushes the screen 8 in theorem_key, on the theorem screen and on the too large
; screen. The reader's own refusals, on libraries whose bytes dist_corrupt.rs changes in the flash with no hook, leave the peak
; of the whole call at: in the enter 12 for far_lib_record given an assertion number past the count (status 5), 18 for
; far_lib_record given a pair list that ends past the library (status 3), where lr_bad is entered at 12 and the 18 is
; reached before it, and 22 for far_lib_glyph given a pair id at the symbol count or above (status 5), where lr_bad_index is
; entered at 12 and the enter's 22 is reached earlier, in lr_cmp24, as on the path that succeeds; the draw's peak stays 26
; with each. The rig's refusals, a hook that answers at the far entry, are not a reader's: in the enter
; far_lib_record 10, far_lib_read 14 and far_lib_glyph 22, in the draw far_lib_label 24 and the rest 26. Only far_lib_read is
; not measured for the reader, and cannot be: lib_record refuses a list with no byte after it in the library, so every read of
; the list is inside it and no library makes far_lib_read refuse what the record accepted. With interrupts on at the call a
; key and the F2 measure as deep as masked in the runs traced, where no handler lands in them. An interrupt taken after the
; deepest instruction adds all its bytes, which dist_forced.rs measures by taking it after each. On its assertion the enter is
; deepest in the seven instructions of lr_cmp24 from its push hl to its ld b,(hl), the draw in the eleven of ui_text_width from
; its push hl to the end of GLYPH_ADV, and none of them runs with interrupts off. The enter then takes 32 and the draw 36 on
; the reference OS, where the keypad scan at pc 047D writes 10, and 26 and 30 on the stub OS, whose handler writes 4. On the
; reference OS at both speeds and on the stub at speed 0 the shell's timer is not pending at the draw's deepest instructions, so
; the 36 and the 30 there are bounds the shell does not produce, while on the stub at speed 1 it is produced and the enter's 32
; and 26 need no wait at either speed. The tests accept the
; masked figure up to the forced one for the enter and the draw, and a run that takes no interrupt there falls between.
; Calls: far_lib_record, far_lib_read, far_lib_glyph and far_lib_label through list_label_text, far_ui_text_width, far_ui_text,
; far_ui_clear, far_ui_truncate, far_ui_title, far_ui_text_centered, far_ui_soft_keys, and app_stage_block, app_strcpy,
; app_dec16 and list_room on this page.
; Cost, in T-states at 6 MHz on the reference OS, each total, the token and the pair pinned within 2 percent in dist_real.rs
; and the parts of a total
; printed there: a token, far_lib_glyph
; and far_ui_text_width, takes 6,311, so placing a pair takes 12,622 and drawing one 17,896 more. Opening frrlem1 of ring, 33
; pairs over 6 rows, takes 1,583,619 (263.9 ms) against 1,800,000: the key 733, dist_enter 448,365, dist_draw 1,060,734 and
; the blit 73,787. DOWN and UP there stay, in 218 and 146. A scroll with its frame takes 1,244,397 to 2,031,154 (207 to 339
; ms) on a library of 16 rows of 6 pairs, over the budget of 300,000: dist_draw reads the glyphs of every pair above the first
; row shown, 12,622 each, and then draws the rows, and dist_open takes 1,249, the title 25,039 and the blit 73,787. No shipped
; assertion has more than six rows, so no shipped screen scrolls. The way back to the theorem screen from rglcom4d, ring's
; costliest open with pairs, is the key 50, the theorem's enter 1,492,152 and its frame 266,609: 1,758,811.

DIST_ROWS	.equ 6
DIST_WIDTH	.equ 94
DIST_RUN	.equ 16
DIST_TABLE_ROWS	.equ 24
DIST_COPY_SIZE	.equ 128
DIST_DOWN	.equ 1
DIST_UP		.equ 2

DV_ASSERT	.equ APP_TEXT
DV_NPAIRS	.equ DV_ASSERT + 2
DV_ROWS		.equ DV_NPAIRS + 2
DV_TOP		.equ DV_ROWS + 2
DV_MODE		.equ DV_TOP + 2
DV_ST		.equ DV_MODE + 1
DV_ROW		.equ DV_ST + 1
DV_LW		.equ DV_ROW + 2
DV_LEFT		.equ DV_LW + 2
DV_PTR		.equ DV_LEFT + 2
DV_BUFN		.equ DV_PTR + 3
DV_BUFP		.equ DV_BUFN + 1
DV_WC		.equ DV_BUFP + 2
DV_WA		.equ DV_WC + 2
DV_X		.equ DV_WA + 2
DV_IDA		.equ DV_X + 2
DV_IDB		.equ DV_IDA + 1
DV_TR		.equ DV_IDB + 1
DV_COMMA	.equ DV_TR + 1
DV_RIGHT	.equ DV_COMMA + 2
DV_CUT		.equ DV_RIGHT + 9
DV_BUF		.equ DV_CUT + LIST_LABEL_MAX + 2
DV_VARS_END	.equ DV_BUF + (2 * DIST_RUN)
#if DV_VARS_END > (APP_TEXT + APP_TEXT_SIZE)
 .error "the Dist screen's variables are longer than APP_TEXT"
#endif
DV_TABLE	.equ DV_VARS_END
DV_NOTE		.equ DV_TABLE + (2 * DIST_TABLE_ROWS)
DV_END		.equ DV_NOTE + 1
#if DV_END > (APP_TEXT + APP_TEXT_SIZE)
 .error "the Dist screen's row table is longer than APP_TEXT"
#endif
DV_BIG		.equ DV_CUT
DV_SKIP		.equ DV_CUT + 1
DV_STOP		.equ DV_CUT + 2
DV_LABEL	.equ FM_SCRATCH + 64
DV_COPY		.equ FM_SCRATCH + DIST_COPY_SIZE
#if DIST_COPY_SIZE + DIST_COPY_SIZE > FM_SCRATCH_SIZE
 .error "the Dist screen's copy of a token runs past FM_SCRATCH"
#endif

#ifdef LIBRARY
; In: HL = the frame.
dist_enter:
	push hl
	pop ix
	ld l, (ix + 2)
	ld h, (ix + 3)
	ld (DV_ASSERT), hl
	call dist_open
	ret nz
	xor a
	ld (DV_MODE), a
	call dist_count
	ret nz
	ld hl, (DV_ROW)
	inc hl
	ld (DV_ROWS), hl
	xor a
	ret

; In: A = the key, HL = the frame.
dist_key:
	cp KEY_CLEAR
	jr z, dsk_pop
	cp KEY_DOWN
	jr z, dsk_down
	cp KEY_UP
	jr nz, dsk_stay
	ld bc, 4
	add hl, bc
	ld e, (hl)
	inc hl
	ld d, (hl)
	ld a, d
	or e
	jr z, dsk_stay
	dec de
	ld a, DIST_UP
	jr dsk_move
dsk_down:
	ld bc, 4
	add hl, bc
	ld e, (hl)
	inc hl
	ld d, (hl)
	inc de
	ld bc, (DV_ROWS)
	ld a, c
	sub DIST_ROWS
	ld c, a
	ld a, b
	sbc a, 0
	ld b, a
	jr c, dsk_stay
	ld a, c
	sub e
	ld a, b
	sbc a, d
	jr c, dsk_stay
	ld a, DIST_DOWN
dsk_move:
	ld (hl), d
	dec hl
	ld (hl), e
	ld (DV_NOTE), a
	ld (scr_patch), a
	ld a, SCR_REDRAW
	ret
dsk_stay:
	ld a, SCR_STAY
	ret
dsk_pop:
	ld a, SCR_POP
	ret

#else
dist_enter:
	xor a
	ret
dist_draw:
	xor a
	ret
dist_key:
	xor a
	ret
#endif

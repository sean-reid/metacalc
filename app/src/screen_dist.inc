; Kind 9, the Dist screen as Dist in crates/mcui/src/screens/dist.rs draws it: the label on the left of the title bar and "dv N"
; on the right, N being the assertion's disjoint pair count in decimal, the pairs "x,y" set in the math font and wrapped over
; six rows, "none" centred on row 3 when there is no pair, and five blank keys. UP and DOWN move the first row shown by one,
; CLEAR goes back to the theorem screen or the too large screen that F2 pushed it from (theorem_key in screen_theorem_key.inc,
; theorem_push_kind in screen_theorem.inc). Every other key stays. The draw is in screen_dist_draw.inc.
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
; token (lt_measure in fm/statement.inc). Placing a pair takes two of each and drawing it takes none more: the first token's
; codes are copied to DV_COPY, FM_SCRATCH + DIST_COPY_SIZE, once it is read, and the pair is drawn as it is placed, the first
; token from the copy, the comma one column after it and the second token, still in FM_SCRATCH, one column after the comma. The
; copy holds at most DIST_COPY_SIZE bytes, the codes and their 0, which the assembler checks against FM_SCRATCH_SIZE. A pair
; with a token of DIST_COPY_SIZE codes or more, which is wider than the row, sets DV_BIG and has both tokens read again for
; their drawing. fm's tables are in bank C inside fm's own sessions and no fm routine returns a symbol's codes, so the screen
; calls nothing of fm, closes nothing and leaves selected and loaded what the theorem screen had: CLEAR runs the theorem
; screen's enter, which loads the assertion and fits it again.
;
; The pairs are read DIST_RUN, 16, at a time with far_lib_read into DV_BUF, and the screen keeps no list of them: dist_walk
; places each pair as it is read. dist_enter walks every pair once with nothing drawn to count the rows, DV_ROWS, which the key
; needs to know the last first row, the rows less 6 and 0 for fewer, and notes in the row table, DV_TABLE, the index of the first
; pair of each of the first DIST_TABLE_ROWS, 24, rows: two bytes a row, 48 bytes. When the rows are fewer than 24 it notes one
; entry more, entry [rows], the pair count, so that entry r + 1 less entry r is the pairs of row r for every row r under 23.
; The draw starts at the first pair of the first row it draws, from the table when that row is in it: DV_PTR is the list's start
; plus two bytes a pair before it, and no pair above it is read. A row past the table is reached by walking on from the first
; pair of row 23 placing pairs with nothing drawn, at 13,869 T-states a pair with its reads on frrlem1 and 13,610 on a library of
; 47 rows of 5 or 6 pairs (81,663 more for the scroll into row 24 than into row 23, the 6 pairs of row 23 placed). A scroll into
; row 24 of that library takes 281,311 and into row 25 349,248, over the budget of 300,000 from row 25, and each row further
; adds the pairs walked at about those 13,600 a pair on that library. On 276 rows of one pair of wide tokens the scroll into row
; 275 takes 3,929,710 and the one into row 23 117,268, so each of the 251 pairs it walks more costs 15,189 with its reads. No
; shipped assertion has more than six rows. The pointer to the next pair is 24 bits, and dist_next carries into its high byte. A
; packed library never crosses there: mcpack keeps every record, at most CHUNK, 16,384 bytes, between two consecutive multiples
; of 4000h, and 10000h is one, so no pair list straddles it;
; dist_straddle.rs moves a record by hand to test the carry.
;
; Partial draws, as scr.z80 says. UP and DOWN that move the first row store DIST_DOWN, 1, or DIST_UP, 2, in scr_patch and in
; DV_NOTE, in the same call, and answer SCR_REDRAW. A draw that finds scr_patch 0, which is every draw after an enter, a land,
; a pop to this screen and the refresh after an auto power down, clears the canvas and draws everything: the title, the rows
; from the first one shown, the keys. A draw that finds it not 0 assumes the frame buffer holds the frame this screen drew last.
; It stages the block, calls dist_open, shifts text rows 1 to 6 by one with far_ui_shift_rows, up for DOWN and down for UP, which
; zeroes the row that enters, and draws the pairs of the entering row only, row top + 5 at text row 6 going down and row top at
; text row 1 going up. For an entering row under 23 the pairs left are the table's next entry less its own, so the walk ends
; when the row's pairs are taken and its read is of that many pairs; for row 23 and past it the walk goes on to the first pair of
; the row after it, which it has read and placed to find the row's end, or to the end of the list when the row is the last. It
; draws no title and no keys, since the title does not depend on the first row, and the canvas marks text rows 1 to 6, so the
; blit sends 7Eh. Any refused read, of the record, the run or a glyph, stores 0 in scr_patch and draws everything from the
; start, which clears whatever the partial draw had done. DV_NOTE is never stale: scr_patch is not 0 only after the latest scr_key ran dist_key,
; which wrote both, and the shell draws once after every key that answers SCR_REDRAW.
;
; Derived state, in APP_TEXT from DV_ASSERT to DV_END, rebuilt by every enter and every draw but for the table and the note:
; DV_ASSERT the assertion, DV_NPAIRS its pair count, DV_ROWS the rows (dist_enter only), DV_TOP the first row shown (dist_draw),
; DV_MODE 0 to count or 1 to draw, DV_ST the status of dist_open in the full draw, DV_ROW the row the walk is on, FFFFh before
; the first pair, DV_LW the width of that row, DV_LEFT the pairs not yet read, DV_PTR the library offset of the next, DV_BUFN the
; pairs in DV_BUF not yet taken and DV_BUFP the next of them, DV_WC the comma's width, DV_WA the first token's width, DV_X the
; pair's x without MARGIN until dist_ink has drawn its first token and the comma, then the pixel column, MARGIN included, the
; second token is drawn at, DV_IDA and DV_IDB its symbols, DV_TR its text row, DV_COMMA the comma's glyph code and a 0, DV_RIGHT
; the title's right text and DV_CUT its left text cut to the room, DV_BUF the run of pairs, DV_TABLE the row table and DV_NOTE the
; key's direction, written by dist_key only, after DV_VARS_END. The table is written by dist_enter only. DV_BIG, DV_SKIP and
; DV_STOP, the walk's flag for a long token and the first and the one past the last of the rows shown it draws, counted from
; DV_TOP, are the first three bytes of DV_CUT, which the title is done with before the walk starts. DV_LABEL, the label before
; it is cut, is in FM_SCRATCH + 64, every glyph read and its terminating 0 are in FM_SCRATCH from its start, as are the label's
; characters while list_label_text reads them, and the copy of the first token is at DV_COPY; dist_watch.rs asserts that nothing
; else of FM_SCRATCH and no byte of APP_TEXT outside DV_ASSERT to DV_END is written. Nothing a Dist draw calls
; between the first token's read and its drawing, far_lib_glyph, far_ui_text_width, far_lib_read, far_ui_text, writes
; FM_SCRATCH + DIST_COPY_SIZE or above: the reader's calls write the buffer they are given, which is at the start, and the
; canvas names no byte of FM_SCRATCH. FM_SCRATCH holds nothing between calls. What else writes APP_TEXT while the screen is open
; or covered: the OS's overwrite of saveSScreen at an auto power down, which takes APP_TEXT, and a notice above the screen, which
; only the error notice can be, pushed when an enter of this screen fails after a power down or a pop, and which writes its own
; title; every one of them ends in the enter of this screen, which derives DV_ROWS and the table again, so the key never reads a
; lost count. The first row lives in the frame and survives both. The key writes bytes 4 and 5 of the frame, scr_patch and
; DV_NOTE when it moves, and nothing when it answers SCR_STAY. Bank B regions written, asserted by dist_watch.rs from the label
; file: dist_enter writes DV_ASSERT to DV_END, FM_SCRATCH, and through its calls LIB_STATE and FAR_VARS; dist_draw writes DV_ASSERT
; to DV_VARS_END, FM_SCRATCH, APP_STAGE (the block and its tag, when it is not this screen's), UI_FRAME and UI_VARS through
; the canvas, and through its calls LIB_STATE and FAR_VARS, and scr_patch when a refusal sends a partial draw to a full one;
; dist_key writes the frame's bytes 4 and 5, scr_patch and DV_NOTE.
;
; Registers: each routine below may destroy AF BC DE HL and IX.
; dist_enter   in: HL = the frame. Counts the rows and fills the table, with entry [rows] when they are under 24. out: A = the
;              reader's status, 0 for good, with Z as A:
;              far_lib_record's from dist_open, far_lib_read's from dist_next, far_lib_glyph's from dist_token. A status makes the
;              shell push the error notice.
; dist_key     in: A = the key, HL = the frame. out: A = SCR_POP for CLEAR; SCR_REDRAW for DOWN when the first row is under
;              DV_ROWS less 6, which is 0 for six rows or fewer, and for UP when it is not 0, with the new first row written to
;              the frame, DIST_DOWN or DIST_UP in scr_patch and DV_NOTE; else SCR_STAY with nothing written.
; dist_draw    in: HL = the frame. Draws as Partial draws above says. The draw has no way to answer and nothing reports its
;              refusals. In a full draw a refusal of far_lib_record leaves the right of the title empty and draws no row and no
;              "none", a refusal of far_lib_label an empty label, a refusal of far_lib_read or far_lib_glyph stops the walk with
;              the pairs before the pair it was reading or placing drawn and nothing of that pair, a pair being drawn when its
;              second token has been read, but for a pair with a token of DIST_COPY_SIZE codes or more: dist_ink reads both
;              tokens again as it draws, and a refusal of the second token's read leaves the pair's first token and the comma
;              drawn. Only a refusal in the enter pushes the error notice; dist_key calls nothing, so it is never refused.
; Flags: undefined on return but for dist_enter's Z, which is the status in A. After CLEAR the theorem screen's enter finds in
; FM_SCRATCH the codes of the last token this screen read, or its label, and reads none of them: FM_SCRATCH holds nothing
; between calls, and the enter writes TV_LABEL and every buffer it reads before it reads them.
; Interrupts and speed: every routine returns with both as at the call, and the screen writes no port 20h and executes no DI.
; The reader's calls and far_ui_clear turn interrupts off for their own length and give the caller's state back; the blit
; is the shell's call, not this screen's.
; Stack, in bytes written below the stack pointer at the entry, the caller's return address counted, with interrupts masked,
; measured and asserted exactly in dist_depth.rs on the stub OS and in dist_real.rs on the reference OS, at both speeds, over
; the long pair in dist_depth_long.rs (24) and past the table in dist_past.rs:
; dist_key 2 on every path; dist_enter 22, which holds whether the reader's descriptor already describes the assertion, as the
; theorem's enter leaves it, or is cold, lr_dn at FFFFh as after a failed far_lib_record, and 12 for an assertion with no
; pair; dist_draw 26 for a full draw, warm or cold, over a pair with a token of DIST_COPY_SIZE codes or more too, 22 for a
; partial draw down or up, 24 when the row that enters has such a pair, whose tokens dist_ink reads again through dist_token,
; one call deeper than the walk's own, and 26 for a partial draw a refusal turns into a full one, whichever pair it was reading;
; the F2 that pushes the screen 8 in theorem_key, on the theorem screen and on the too large screen. The
; reader's own refusals, on libraries whose bytes dist_corrupt.rs changes in the flash with no hook, leave the peak of the
; whole call at: in the enter 12 for far_lib_record given an assertion number past the count (status 5), 18 for far_lib_record
; given a pair list that ends past the library (status 3), where lr_bad is entered at 12 and the 18 is reached before it, and
; 22 for far_lib_glyph given a pair id at the symbol count or above (status 5), where lr_bad_index is entered at 12 and the
; enter's 22 is reached earlier, in lr_cmp24, as on the path that succeeds; the draw's peak stays 26 with each. The rig's
; refusals, a hook that answers at the far entry, are not a reader's: in the enter far_lib_record 10, far_lib_read 14 and
; far_lib_glyph 22, in the draw far_lib_label 24 and the rest 26. Only far_lib_read is not measured for the reader, and cannot
; be: lib_record refuses a list with no byte after it in the library, so every read of the list is inside it and no library
; makes far_lib_read refuse what the record accepted. With interrupts on at the call a key and the F2 measure as deep as masked
; in the runs traced, where no handler lands in them. An interrupt taken after the deepest instruction adds all the handler's
; bytes, which dist_forced.rs and dist_forced_scroll.rs measure by taking it after each deepest instruction. The enter is deepest
; in the seven instructions of lr_cmp24 from its push hl to its ld b,(hl), the full draw in the eleven of ui_text_width from its
; push hl to the end of GLYPH_ADV, the partial draw in lr_cmp24's seven again, reached through far_lib_glyph whether the pair is
; copied aside or read twice; none of them runs with interrupts off. The handler writes 4 bytes, lowest at 0163, on the stub OS.
; On the reference OS, in app code with interrupts on, it writes 4 lowest at 0237 when the OS's second timer is served first
; (status 0Eh, mask 0Fh), 10 lowest at 047D through the keypad scan (status 0Ah, mask 0Bh), and 16 lowest at 2B62 when a first
; timer interrupt finds bit 0 of the byte at iy+16h and bit 7 of the byte at iy+0Fh set: bit 0 at pc 0170, bit 7 and the OS's
; page call at pc 0172 and 0176. Measured once on the reference OS and kept by no test: _GetKey's loop sets bit 0 before each
; halt and the second timer's second pass clears it, at pc 021C, within a timer cycle of a key's return, so a draw runs with it
; clear and the 16 was not seen in a screen's call in normal use. The tests reach it by holding the bit set, masking interrupts for the draw and taking the second timer out of the
; mask for one instruction, with bit 7 set as the runs find it, and after a power down by setting both bits by hand. In the key
; wait the handler writes 16 at each tick and 32 for the auto power down, and ON pressed as the wait returns can put 24 at
; app_key's first instruction after its ei, each measured once and kept by no test; no draw of this screen runs in either. The worst handler forced in a screen's call is 16, the figure to add to a masked
; depth. Each figure
; below is the masked depth and the handler's bytes, asserted exactly:
; the enter 26 on the stub and 32 on the reference OS, and the full draw 30 and 36, the sums with the 16 being 38 and 42, run
; with F2 held, which leaves the mask at 0Bh: only the scan's 10 is measured there, in dist_forced.rs, and the 4 and the 16 are
; not reached;
; the partial draw 26 on the stub and 26, 32 or 38 on the reference OS by the handler's 4, 10 or 16, and over a long pair 28 on
; the stub and 28, 34 or 40, in dist_forced_scroll.rs for SEVEN, the long pair, the scrolls into rows 23 and 24 of dvall, into
; the last row of an assertion of 24 rows and of 25, and up into rows 22 to 25 of 276 rows; 38 and 40 are reached with an arrow
; held and the second timer out of the mask for one instruction;
; the full draw a refusal in the partial draw falls back on, and the full draw of an arrow pressed straight after a power
; down's refresh, whose scr_patch the shell clears, with the arrow held, 30 on the stub and 30, 36 or 42 on the reference OS, in
; dist_forced_scroll.rs; both have the eleven deepest instructions of ui_text_width. After a power down only SEVEN's first rows
; are forced, not a draw past the row table.
; On the reference OS at both speeds and on the stub at speed 0 the shell's timer is not pending at the full draw's deepest
; instructions, so its 30 and 36 there are bounds the shell does not produce, while on the stub at speed 1 it is produced and
; the enter's need no wait at either speed. A run that takes no interrupt there falls between the masked figure and the
; worst one, which dist_depth.rs accepts as handler(real), 10, for F2 and dist_depth_long.rs and dist_past.rs as
; handler_held(real), 16, for an arrow.
; Calls: far_lib_record, far_lib_read, far_lib_glyph and far_lib_label through list_label_text, far_ui_text_width, far_ui_text,
; far_ui_clear, far_ui_shift_rows, far_ui_truncate, far_ui_title, far_ui_text_centered, far_ui_soft_keys, and app_stage_block,
; app_strcpy, app_dec16 and list_room on this page.
; Cost, in T-states at 6 MHz on the reference OS, each total pinned within 2 percent in dist_real.rs and the parts of a total
; printed there: a token, far_lib_glyph and far_ui_text_width, takes 6,362, so placing a pair takes 12,724 and placing and
; drawing the 33 pairs of frrlem1 takes 18,799 a pair with the reads of its runs. Opening frrlem1 of ring, 33 pairs over 6
; rows, takes 1,184,832 (197.5 ms) against 1,800,000: the key 733, dist_enter 455,708, dist_draw 654,604 and the blit 73,787.
; DOWN and UP there stay, in 218 and 146. A scroll by one row with its frame takes 186,062 to 189,085 (31.0 to 31.5 ms) on a
; library of 16 rows of 6 pairs, under the budget of 300,000: the key 276 down and 224 up, dist_open 1,249, the shift 13,807
; down and 13,811 up, the seek, the row's end and the read of its 6 pairs 3,163, the 6 pairs of the row 109,032 to 112,055, the
; rest of the draw about 1,090 and the blit of 7Eh 57,498. The way back to the theorem screen
; from rglcom4d, ring's costliest open with pairs, is the key 50, the theorem's enter 1,492,152 and its frame 266,609: 1,758,811.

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

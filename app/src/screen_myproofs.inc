; Kind 12, My proofs as MyProofs in crates/mcui/src/screens/my_proofs.rs draws and moves it, on the Try page beside try_list.inc,
; with a library. The title "My proofs" and the count as "N/16" (the true count to 255, so 17 shows as "17/16"), up to six rows from
; the first shown, each with the saved proof's label, or "MP" and four upper case hex digits when it is not sound, on the left
; and its state on the right: "done", "1 step", "N steps", "changed", "damaged" or "not a proof", "* " in front for an archived
; variable. The keys are Open on F1 and Del on F5, and with no row "none" on row 3 and no keys. Reached from Libraries
; through the stubs of screens.inc. ENTER and F1 open the row (screen_myproofs_open.inc) and F5 asks whether to delete it (screen_myproofs_del.inc).
;
; Frame: byte 1 the cursor, byte 2 the first row shown, bytes 3 and 4 the number of the variable under the cursor, byte 5 the
; mode: bit 7 set when bytes 3 and 4 hold a number, which a fresh frame and an empty list do not, bit 0 set in the question
; Del asks and clear in the list, bytes 6 and 7 the length and bytes 8 and 9 the sum word of the variable the question is about,
; which are 0 in the list. Byte 10 is not used and stays 0, as does everything else.
;
; ts_delete is called from exactly one place in the app, the F1 of the question (mpa_yes in screen_myproofs_del.inc), with the
; number, length and sum word the frame holds.
;
; The list lies in APP_TEXT: MP_TABLE, the 128 bytes ts_list fills (4 bytes for each of 32 rows, try_list.inc), then the
; frame's address, the rows, the count and the draw's two counters. The constant strings are copied by every draw to MP_TEXT,
; at the start of APP_BUF, over the check counts of the stages, which Libraries counts again whenever it is entered; the
; strings built at run time are in R, the 126 bytes of APP_STAGE's data, whose tag every draw clears. The label of a row is
; read by list_label_text through FM_SCRATCH, the reader's buffer, and written to MR_LABEL; ts_list's bytes 0 to 38 of
; FM_SCRATCH are its own and are dead once it has returned, and nothing else holds FM_SCRATCH while this screen is on top.
;
; myp_enter    in: HL = the frame. out: A = 0. Lists the saved proofs (ts_list) and the count. The cursor is the row of the frame's
;              number when bit 7 of byte 5 is set and the table holds it, else the old cursor, or the last row when that is past
;              the end; the first row shown moves as little as it must to show the cursor and is pulled up so that no row below
;              the table shows; the frame's number is the cursor row's. A frame in the question whose number the table no longer holds goes back to the
;              list. The shell runs it again after a power down, which keeps the question, and every time a screen above closes.
; myp_draw     in: HL = the frame. Draws the whole screen, or the question when the frame is in it (myp_draw_ask). Destroys every
;              register but IY.
; myp_key      in: A = the key, HL = the frame. UP and DOWN move the cursor a row and LEFT and RIGHT six, stopping at the ends,
;              and answer SCR_REDRAW; a key that moves nothing and every other key answer SCR_STAY; CLEAR answers SCR_POP.
;              ENTER and F1 with a row answer SCR_PUSH, as myp_open says, and stay with none. F5 with a row is myp_del, and every
;              key in the question is myp_ask's (screen_myproofs_del.inc).
;
; The shell calls enter, draw and key with interrupts as the key wait leaves them (on after the first frame), and each routine
; leaves them as it found them: nothing here changes them, and the reader and the OS's flash copy give back the state they find
; (tests/try_session/myp_ei.rs). The stack figures are with interrupts off; an interrupt taken adds the handler's frame, the stub OS handler's 4 bytes,
; up to 16 on the reference OS as forced in screen_dist.inc; neither is measured in this screen.
; Stack, the stub's return address counted, interrupts off: the enter 18 bytes with no proof, 24 with one and 26 with more on
; the stub OS, and 40 on the reference OS when a proof is archived (ts_list's 34 for the OS's flash copy and the enter's 6); the draw 22 bytes with no row and
; 30 with rows and 28 for the question; a key 8 but Del and Open (screen_myproofs_open.inc), Del using 26 bytes on the stub OS and 40 on the reference OS, 14 when
; it pushes a notice for an archived or foreign row, and F1 in the question, 30 and 44. Cost on the reference OS at 6 MHz, from tests/try_session/myp_cost.rs: the enter 9,629 T-states with
; no proof, 22,944 with 1, 83,134 with 6, 211,029 with 16 and 261,585 with 16 archived; the draw 30,699 with no row, 57,049 with
; 1 row and 148,946 to 163,344 with 6; a key 368 to 900; the first frame from ENTER on Libraries to the end of the blit 499,272
; at the most (16 archived), so every row is drawn at once. From tests/try_session/myp_del_cost.rs with 16 proofs and the cursor on
; the first row: Del 7,273 T-states (7,273 to 17,218 by where the variable lies) and the question's draw 60,280; No 560 and the list's
; draw 154,350; Yes 253,526 and the list's draw 161,447; a notice for an archived row 1,315 and a foreign one 1,344.

MP_TABLE	.equ APP_TEXT
MP_TABLE_SIZE	.equ 128
MP_FRAME	.equ MP_TABLE + MP_TABLE_SIZE
MP_ROWS		.equ MP_FRAME + 2
MP_COUNT	.equ MP_ROWS + 1
MP_I		.equ MP_COUNT + 1
MP_ROW		.equ MP_I + 1
MP_ENT		.equ MP_ROW + 1
MP_END		.equ MP_ENT + 2
MP_VISIBLE	.equ 6
#if MP_END > (APP_TEXT + APP_TEXT_SIZE)
 .error "the My proofs screen's variables are longer than APP_TEXT"
#endif
#if MP_TABLE_SIZE != (TL_MAX_ROWS * 4)
 .error "the My proofs table holds the rows ts_list writes"
#endif

MP_TEXT		.equ APP_BUF
MR_RIGHT	.equ APP_STAGE_DATA
MR_RIGHT_SIZE	.equ 16
MR_COUNT	.equ MR_RIGHT + MR_RIGHT_SIZE
MR_COUNT_SIZE	.equ 8
MR_LABEL	.equ MR_COUNT + MR_COUNT_SIZE
MR_CUT		.equ MR_LABEL + LIST_LABEL_MAX + 1
MR_END		.equ MR_CUT + LIST_LABEL_MAX + 2
#if MR_END > (APP_STAGE + APP_STAGE_SIZE)
 .error "the My proofs rows' strings do not fit R"
#endif

myp_enter:
	ld (MP_FRAME), hl
	ld hl, MP_TABLE
	call ts_list
	ld (MP_ROWS), a
	ld a, b
	ld (MP_COUNT), a
	ld ix, (MP_FRAME)
	ld a, (MP_ROWS)
	or a
	jr z, mpe_zero
	bit 7, (ix + 5)
	jr z, mpe_keep
	ld b, a
	ld c, 0
	ld hl, MP_TABLE
mpe_find:
	ld a, (hl)
	cp (ix + 3)
	jr nz, mpe_next
	inc hl
	ld a, (hl)
	dec hl
	cp (ix + 4)
	jr z, mpe_found
mpe_next:
	inc hl
	inc hl
	inc hl
	inc hl
	inc c
	djnz mpe_find
mpe_keep:
	call mp_unask
	ld a, (MP_ROWS)
	dec a
	cp (ix + 1)
	jr c, mpe_place
	ld a, (ix + 1)
	jr mpe_place
mpe_found:
	ld a, c
	jr mpe_place
mpe_zero:
	call mp_unask
	xor a
mpe_place:
	call mp_place
	xor a
	ret

; In: IX = the frame, A = the cursor row, MP_ROWS. Writes the cursor, the first row shown moved as little as it must to show
; the cursor and no further than the last full window, and the number of the cursor's row, with bit 7 of byte 5 set; with no
; row the number is 0 and the bit clear. Destroys AF BC DE HL.
mp_place:
	ld (ix + 1), a
	ld c, a
	ld a, (ix + 2)
	cp c
	jr c, mpp_below
	ld a, c
	jr mpp_top
mpp_below:
	add a, MP_VISIBLE - 1
	cp c
	ld a, (ix + 2)
	jr nc, mpp_top
	ld a, c
	sub MP_VISIBLE - 1
mpp_top:
	ld b, a
	ld a, (MP_ROWS)
	sub MP_VISIBLE
	jr nc, mpp_limit
	xor a
mpp_limit:
	cp b
	jr c, mpp_set
	ld a, b
mpp_set:
	ld (ix + 2), a
	ld a, (MP_ROWS)
	or a
	jr z, mpp_empty
	ld l, (ix + 1)
	ld h, 0
	add hl, hl
	add hl, hl
	ld de, MP_TABLE
	add hl, de
	ld a, (hl)
	ld (ix + 3), a
	inc hl
	ld a, (hl)
	ld (ix + 4), a
	set 7, (ix + 5)
	ret
mpp_empty:
	ld (ix + 3), a
	ld (ix + 4), a
	res 7, (ix + 5)
	ret

myp_key:
	push hl
	pop ix
	bit 0, (ix + 5)
	jp nz, myp_ask
	cp KEY_CLEAR
	jr z, mpk_pop
	ld c, a
	ld a, (MP_ROWS)
	or a
	jr z, mpk_stay
	ld b, a
	ld e, (ix + 1)
	ld a, c
	cp KEY_ENTER
	jp z, myp_open
	cp KEY_F1
	jp z, myp_open
	cp KEY_F5
	jp z, myp_del
	cp KEY_UP
	jr z, mpk_up
	cp KEY_DOWN
	jr z, mpk_down
	cp KEY_LEFT
	jr z, mpk_left
	cp KEY_RIGHT
	jr nz, mpk_stay
	ld a, e
	add a, MP_VISIBLE
	jr mpk_high
mpk_down:
	ld a, e
	inc a
mpk_high:
	cp b
	jr c, mpk_to
	ld a, b
	dec a
	jr mpk_to
mpk_up:
	ld a, e
	sub 1
	jr mpk_low
mpk_left:
	ld a, e
	sub MP_VISIBLE
mpk_low:
	jr nc, mpk_to
	xor a
mpk_to:
	cp e
	jr z, mpk_stay
	call mp_place
	ld a, SCR_REDRAW
	ret
mpk_stay:
	ld a, SCR_STAY
	ret
mpk_pop:
	ld a, SCR_POP
	ret

#include "screen_myproofs_open.inc"
#include "screen_myproofs_del.inc"

; In: HL = the frame. Clears the screen and draws the title with its count, the rows from the first shown and the keys, or
; "none" and no keys with no row. Destroys every register but IY.
myp_draw:
	ld (MP_FRAME), hl
	ld hl, 0
	ld (APP_STAGE_TAG), hl
	call tyf_ui_clear
	ld ix, (MP_FRAME)
	bit 0, (ix + 5)
	jp nz, myp_draw_ask
	ld hl, mp_block
	ld de, MP_TEXT
	ld bc, MP_BLOCK_SIZE
	ldir
	ld a, (MP_COUNT)
	ld l, a
	ld h, 0
	ld de, MR_COUNT
	call tyf_dec
	ld hl, mp_of_max
	call mp_copy
	ld hl, MP_STR_TITLE
	ld de, MR_COUNT
	call tyf_ui_title
	ld a, (MP_ROWS)
	or a
	jr nz, mpd_rows
	ld hl, MP_STR_NONE
	ld b, 3
	call tyf_ui_text_centered
	ld hl, MP_KEYS_NONE
	jp tyf_ui_soft_keys
mpd_rows:
	ld ix, (MP_FRAME)
	ld a, (ix + 2)
	ld (MP_I), a
	ld a, 1
	ld (MP_ROW), a
mpd_loop:
	ld a, (MP_I)
	ld hl, MP_ROWS
	cp (hl)
	jr nc, mpd_keys
	call mp_draw_row
	ld hl, MP_I
	inc (hl)
	ld hl, MP_ROW
	inc (hl)
	ld a, (hl)
	cp MP_VISIBLE + 1
	jr c, mpd_loop
mpd_keys:
	ld hl, MP_KEYS
	jp tyf_ui_soft_keys

; In: HL = a string of glyph codes ended by 0, DE = where to write. Copies it with its 0. Out: DE = the 0's address. Destroys
; AF BC HL.
mp_copy:
	ldi
	dec hl
	ld a, (hl)
	inc hl
	or a
	jr nz, mp_copy
	dec de
	ret

myp_hex:
	FAR_JUMP_ENTRY(app_hex_byte)

; In: MP_I the table row to draw, MP_ROW its screen row. Builds the row's right text in MR_RIGHT and its left text in
; MR_LABEL, cuts the label to the room the right text leaves in MR_CUT and draws the row, inverted for the cursor's.
mp_draw_row:
	call mp_row_text
	ld hl, MR_RIGHT
	call tyf_room
	ld hl, MR_LABEL
	ld de, MR_CUT
	ld b, LIST_LABEL_MAX + 2
	call tyf_ui_truncate
	ld ix, (MP_FRAME)
	ld a, (ix + 1)
	ld hl, MP_I
	cp (hl)
	ld c, 0
	jr nz, mrw_draw
	inc c
mrw_draw:
	ld a, (MP_ROW)
	ld b, a
	ld hl, MR_CUT
	ld de, MR_RIGHT
	jp tyf_ui_list_row

; In: MP_I the table row. Builds the row's right text in MR_RIGHT and its left text in MR_LABEL. Out: MP_ENT. Destroys every
; register but IY.
mp_row_text:
	ld a, (MP_I)
	ld l, a
	ld h, 0
	add hl, hl
	add hl, hl
	ld de, MP_TABLE
	add hl, de
	ld (MP_ENT), hl
	push hl
	pop ix
	ld de, MR_RIGHT
	bit 2, (ix + 2)
	jr z, mrw_state
	ld a, UI_FONT_CH_2A
	ld (de), a
	inc de
	ld a, UI_FONT_CH_20
	ld (de), a
	inc de
mrw_state:
	ld a, (ix + 2)
	and 3
	jr nz, mrw_other
	ld hl, mp_done
	bit 3, (ix + 2)
	jr nz, mrw_text
	ld a, (ix + 3)
	ld l, a
	ld h, 0
	call tyf_dec
	ld ix, (MP_ENT)
	ld hl, mp_steps
	ld a, (ix + 3)
	cp 1
	jr nz, mrw_text
	ld hl, mp_step
	jr mrw_text
mrw_other:
	ld hl, mp_changed
	dec a
	jr z, mrw_text
	ld hl, mp_damaged
	dec a
	jr z, mrw_text
	ld hl, mp_foreign
mrw_text:
	call mp_copy
	ld ix, (MP_ENT)
	ld a, (ix + 2)
	and 3
	jr nz, mrw_hex
	ld l, (ix + 0)
	ld h, (ix + 1)
	ld de, MR_LABEL
	call tyf_label
	or a
	ret z
	xor a
	ld (MR_LABEL), a
	ret
mrw_hex:
	ld hl, MR_LABEL
	ld (hl), UI_FONT_CH_4D
	inc hl
	ld (hl), UI_FONT_CH_50
	inc hl
	ld a, (ix + 0)
	push af
	ld a, (ix + 1)
	call myp_hex
	pop af
	call myp_hex
	ret

mp_done:
	.db UI_FONT_CH_64, UI_FONT_CH_6F, UI_FONT_CH_6E, UI_FONT_CH_65, 0
mp_step:
	.db UI_FONT_CH_20, UI_FONT_CH_73, UI_FONT_CH_74, UI_FONT_CH_65, UI_FONT_CH_70, 0
mp_steps:
	.db UI_FONT_CH_20, UI_FONT_CH_73, UI_FONT_CH_74, UI_FONT_CH_65, UI_FONT_CH_70, UI_FONT_CH_73, 0
mp_changed:
	.db UI_FONT_CH_63, UI_FONT_CH_68, UI_FONT_CH_61, UI_FONT_CH_6E, UI_FONT_CH_67, UI_FONT_CH_65, UI_FONT_CH_64, 0
mp_damaged:
	.db UI_FONT_CH_64, UI_FONT_CH_61, UI_FONT_CH_6D, UI_FONT_CH_61, UI_FONT_CH_67, UI_FONT_CH_65, UI_FONT_CH_64, 0
mp_foreign:
	.db UI_FONT_CH_6E, UI_FONT_CH_6F, UI_FONT_CH_74, UI_FONT_CH_20, UI_FONT_CH_61, UI_FONT_CH_20, UI_FONT_CH_70, UI_FONT_CH_72, UI_FONT_CH_6F, UI_FONT_CH_6F, UI_FONT_CH_66, 0
mp_of_max:
	.db UI_FONT_CH_2F, UI_FONT_CH_31, UI_FONT_CH_36, 0

; The strings the canvas reads, which every draw copies to MP_TEXT.
mp_block:
mb_title:
	.db UI_FONT_CH_4D, UI_FONT_CH_79, UI_FONT_CH_20, UI_FONT_CH_70, UI_FONT_CH_72, UI_FONT_CH_6F, UI_FONT_CH_6F, UI_FONT_CH_66, UI_FONT_CH_73, 0
mb_none:
	.db UI_FONT_CH_6E, UI_FONT_CH_6F, UI_FONT_CH_6E, UI_FONT_CH_65, 0
mb_open:
	.db UI_KEY_FONT_CH_4F, UI_KEY_FONT_CH_70, UI_KEY_FONT_CH_65, UI_KEY_FONT_CH_6E, 0
mb_del:
	.db UI_KEY_FONT_CH_44, UI_KEY_FONT_CH_65, UI_KEY_FONT_CH_6C, 0
mb_blank:
	.db 0
mb_keys:
	.dw MP_STR_OPEN, MP_STR_BLANK, MP_STR_BLANK, MP_STR_BLANK, MP_STR_DEL
mb_keys_none:
	.dw MP_STR_BLANK, MP_STR_BLANK, MP_STR_BLANK, MP_STR_BLANK, MP_STR_BLANK
mp_block_end:
MP_STR_TITLE	.equ MP_TEXT + (mb_title - mp_block)
MP_STR_NONE	.equ MP_TEXT + (mb_none - mp_block)
MP_STR_OPEN	.equ MP_TEXT + (mb_open - mp_block)
MP_STR_DEL	.equ MP_TEXT + (mb_del - mp_block)
MP_STR_BLANK	.equ MP_TEXT + (mb_blank - mp_block)
MP_KEYS		.equ MP_TEXT + (mb_keys - mp_block)
MP_KEYS_NONE	.equ MP_TEXT + (mb_keys_none - mp_block)
MP_BLOCK_SIZE	.equ mp_block_end - mp_block
#if MP_BLOCK_SIZE > (APP_LIST - APP_BUF)
 .error "the My proofs screen's strings are longer than the bytes before APP_LIST"
#endif

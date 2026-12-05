; The Try screen's candidate list (screen_try.inc has the kind's header): the theorems whose conclusion fits the goal,
; in database order, each with the goals it would leave. The scan runs in idle slices and keeps what it has found in
; the block after the engine's workspace in MCWORK (try_session.inc has the offsets), so it survives a notice, a
; power down and a wake.
;
; The reset, at every landing and nowhere else (tyu_land, and te_started for a fresh Try): ty_reset empties the list,
; notes the goal in CB_GOAL, resolves the goal's term into CB_KEY and packs the engine's arities into CB_ARITY. The
; engine's table may lie above C000h, where lib_pack refuses it, so the reset copies its 128 bytes to APP_BUF + 72 (TS_ATAB,
; 128 bytes, which only the reset touches and lib_pack reads) and packs from there into the 64 bytes at APP_BUF + 8. A
; goal that is a bare unknown (CB_UNK set), no goal, a term eg_resolve refuses and a refusal of lib_pack leave CB_DONE
; at CBD_NEVER, 2, with no scan; any other leaves it 0, and a scan that ends sets it to 1. The list area is blank for
; CBD_NEVER, except for the bare unknown, whose area says so, since the calculator cannot say what fits.
;
; A slice (ty_scan, called by try_idle for a settled frame) finds the workspace with ts_find, copies the key to EG_ITEM
; and the packed arities and lib_scan's block to APP_BUF (the block, whose arities word is the copy's address, then
; the 64 bytes), and calls lib_scan for TS_BUDGET, 32, assertions, a call that stays near the longest eg_try. On found it makes one eg_try for the assertion and,
; for an answer of 0 or one of the four cap statuses, whose E is the assertion's hypothesis count, appends the
; assertion's number and E to the list; every other answer of eg_try is a miss and appends nothing. The scan is done at
; CB_MAX entries and at lib_scan's end. Any other status of lib_scan (2, 3, 4, 5, 9, 13: a damaged library, a closed
; reader, a goal or table the reader refuses) also ends it with what was found, since every entry is an assertion the
; engine accepted and the list is a prefix of the whole one in database order. CB_NEXT is the first assertion not
; looked at. Out: SCR_STAY with carry set while the scan goes on, SCR_REDRAW with carry set and scr_patch set when
; the slice changed what is drawn, and the same with carry clear for the slice that ends it.
;
; The mark: CB_MARK is 1 while the title shows the ellipsis for this scan. The first slice that leaves the scan
; running sets it and asks for the title patch; the slice that ends it clears it and asks for the title patch if it
; was set. A scan that ends in its first slice never shows it. A hit whose row lies in the window of the Candidates
; view asks for that one row, the title's patch too when the mark goes up in the same slice; a slice that ends the scan
; with no hit asks for the list's text. The patches are screen_try_part.inc's: TYP_TITLE to TYP_TITLE_ROW.
;
; Writes of a slice: TY_BASE, TY_LOG, TC_CB, TC_FLAGS, scr_patch, CB_NEXT, CB_COUNT, CB_DONE, CB_MARK and a list entry
; in the block, EG_ITEM (the key), APP_BUF's first 72 bytes, and what lib_scan and eg_try write (LIB_BOUNCE, the
; reader's state, EG_FIXED, the engine's scratch). It makes no OS call but ts_find's. Interrupts, the memory ports
; and SP are as the caller had them at the return. The stack is 30 bytes below the return address on the stub OS and 38
; on the reference OS, interrupts off, at the deepest instruction, which is inside the OS's lookup under ts_find; an
; interrupt taken adds the handler's frame, 2 bytes on the stub and at most 10 on the reference OS.

TS_BUDGET	.equ 32
CBD_NEVER	.equ 2
TS_BLK		.equ APP_BUF
TS_BLK_ARITY	.equ TS_BLK + 8
TC_CB		.equ TY_TP
TC_N		.equ TY_TEND
TC_K		.equ TY_OUT
TC_FLAGS	.equ TY_OUT + 1
TC_AT		.equ TY_STK
TC_ROW		.equ TY_STK + 1
TC_LEFT		.equ TY_CONSTS
TC_COUNT	.equ TY_SYN
TS_ATAB		.equ TS_BLK_ARITY + CB_ARITY_SIZE
#if (TS_ATAB + EG_ARITY_SIZE) > (APP_TEXT + APP_TEXT_SIZE)
 .error "the reset's copy of the engine's arities does not fit APP_TEXT"
#endif
#if TS_BLK_ARITY + CB_ARITY_SIZE > TY_TEXT + TB_SIZE
 .error "lib_scan's block and the packed arities are meant to lie over the constant strings of a draw"
#endif

; In: TY_BASE, TY_GOAL. Out: nothing; the block is as the header says. Destroys every register but IY.
ty_reset:
	call ty_cb
	xor a
	ld (ix + CB_NEXT), a
	ld (ix + CB_NEXT + 1), a
	ld (ix + CB_COUNT), a
	ld (ix + CB_MARK), a
	ld (ix + CB_UNK), a
	ld (ix + CB_KLEN), a
	ld a, CBD_NEVER
	ld (ix + CB_DONE), a
	ld a, (TY_GOAL)
	ld (ix + CB_GOAL), a
	inc a
	ret z
	ld a, (TY_GOAL)
	call tyf_eg_goal
	or a
	ret nz
	ld e, (hl)
	inc hl
	ld d, (hl)
	ex de, hl
	ld de, (TY_BASE)
	push hl
	ld hl, EG_SIZE + CB_KEY
	add hl, de
	ex de, hl
	pop hl
	ld bc, CB_KEY_SIZE
	call tyf_eg_resolve
	or a
	ret nz
	call ty_cb
	ld (ix + CB_KLEN), c
	ld a, (ix + CB_KEY)
	cp $FF
	jr nz, tr_pack
	ld (ix + CB_UNK), 1
	ret
tr_pack:
	ld hl, (TY_BASE)
	ld de, EG_ARITY
	add hl, de
	ld de, TS_ATAB
	ld bc, EG_ARITY_SIZE
	ldir
	ld hl, TS_ATAB
	ld de, TS_BLK_ARITY
	call tyf_lib_pack
	or a
	ret nz
	ld hl, (TY_BASE)
	ld de, EG_SIZE + CB_ARITY
	add hl, de
	ex de, hl
	ld hl, TS_BLK_ARITY
	ld bc, CB_ARITY_SIZE
	ldir
	call ty_cb
	ld (ix + CB_DONE), 0
	ret

; In: TY_BASE. Out: IX = the block. Destroys HL DE.
ty_cb:
	ld hl, (TY_BASE)
	ld de, EG_SIZE
	add hl, de
	ld (TC_CB), hl
	push hl
	pop ix
	ret

; In: IX = the frame, TY_FRAME. A slice of the scan, for a settled frame. Out: as the header says.
ty_scan:
	call ts_find
	jr c, tsc_none
	ld (TY_BASE), hl
	ld (TY_LOG), de
	call ty_cb
	ld a, (ix + CB_DONE)
	or a
	jr nz, tsc_none
	ld c, (ix + CB_KLEN)
	ld b, 0
	ld hl, (TC_CB)
	ld de, CB_KEY
	add hl, de
	ld de, TY_TERM
	ldir
	ld hl, (TC_CB)
	ld de, CB_ARITY
	add hl, de
	ld de, TS_BLK_ARITY
	ld bc, CB_ARITY_SIZE
	ldir
	ld hl, (TC_CB)
	ld e, (hl)
	inc hl
	ld d, (hl)
	ld (TS_BLK), de
	ld ix, (TY_FRAME)
	ld l, (ix + 2)
	ld h, (ix + 3)
	ld (TS_BLK + 2), hl
	ld hl, TS_BUDGET
	ld (TS_BLK + 4), hl
	ld hl, TS_BLK_ARITY
	ld (TS_BLK + 6), hl
	xor a
	ld (TC_FLAGS), a
	ld hl, (TC_CB)
	ld de, CB_KLEN
	add hl, de
	ld c, (hl)
	ld b, 0
	ld de, TY_TERM
	ld hl, TS_BLK
	call tyf_lib_scan
	or a
	jr z, tsc_found
	cp LIB_SCAN_MORE
	jr z, tsc_more
	call ty_cb
	ld (ix + CB_DONE), 1
	jp tsc_report
tsc_none:
	xor a
	ret
tsc_more:
	call tsc_store
	jp tsc_report
tsc_found:
	push hl
	call tsc_store
	ld hl, (TC_CB)
	ld de, CB_GOAL
	add hl, de
	ld a, (hl)
	pop hl
	push hl
	call tyf_eg_try
	pop hl
	ld c, e
	or a
	jr z, tsc_add
	cp EG_CAP_GOALS
	jr z, tsc_add
	cp EG_CAP_UNKNOWNS
	jr z, tsc_add
	cp EG_CAP_HEAP
	jr z, tsc_add
	cp EG_CAP_CONDS
	jr nz, tsc_report
tsc_add:
	push hl
	call ty_cb
	ld a, (ix + CB_COUNT)
	ld l, a
	ld h, 0
	ld d, h
	ld e, l
	add hl, hl
	add hl, de
	ld de, CB_LIST
	add hl, de
	ld de, (TC_CB)
	add hl, de
	pop de
	ld (hl), e
	inc hl
	ld (hl), d
	inc hl
	ld (hl), c
	inc (ix + CB_COUNT)
	ld a, (ix + CB_COUNT)
	cp CB_MAX
	jr c, tsc_window
	ld (ix + CB_DONE), 1
tsc_window:
	ld hl, (TY_FRAME)
	ld de, TYF_VIEW
	add hl, de
	ld a, (hl)
	or a
	jr nz, tsc_report
	ld hl, (TY_FRAME)
	ld de, TYF_FIRST
	add hl, de
	ld b, (hl)
	ld hl, (TY_FRAME)
	ld de, TYF_ROWS
	add hl, de
	ld c, (hl)
	ld a, (ix + CB_COUNT)
	dec a
	sub b
	jr c, tsc_report
	ld e, a
	ld a, 5
	sub c
	dec a
	cp e
	jr c, tsc_report
	ld a, 4
	ld (TC_FLAGS), a

; The scan's state after a slice. In: TC_FLAGS the list's bit (2). Out: as the header says.
tsc_report:
	call ty_cb
	ld a, (ix + CB_DONE)
	or a
	jr z, tsr_running
	ld a, (ix + CB_MARK)
	ld (ix + CB_MARK), 0
	or a
	jr z, tsr_empty
	ld hl, TC_FLAGS
	set 0, (hl)
tsr_empty:
	ld a, (ix + CB_COUNT)
	or a
	jr nz, tsr_answer
	ld hl, (TY_FRAME)
	ld de, TYF_VIEW
	add hl, de
	ld a, (hl)
	or a
	jr nz, tsr_answer
	ld hl, TC_FLAGS
	set 1, (hl)
	jr tsr_answer
tsr_running:
	ld a, (ix + CB_MARK)
	or a
	jr nz, tsr_answer
	ld (ix + CB_MARK), 1
	ld hl, TC_FLAGS
	set 0, (hl)
tsr_answer:
	ld a, (TC_FLAGS)
	or a
	jr z, tsr_plain
	add a, TYP_TITLE - 1
	ld (scr_patch), a
	ld a, SCR_REDRAW
	jr tsr_carry
tsr_plain:
	ld a, SCR_STAY
tsr_carry:
	ld b, a
	ld a, (ix + CB_DONE)
	cp 1
	ld a, b
	ret

; In: TS_BLK, TC_CB. Writes lib_scan's next into CB_NEXT. Destroys DE HL.
tsc_store:
	ld de, (TS_BLK)
	ld hl, (TC_CB)
	ld (hl), e
	inc hl
	ld (hl), d
	ret

; The list in the Candidates view, from the row after "hyps: N": the rows from the frame's first shown, as many as the
; rows the goal leaves (5 less its rows in TY_ROWS), each the label cut to the room its right text leaves and at the
; right "+k" with the mark's glyph and a space before it for an assertion the status table marks unchecked or failed,
; the cursor's row inverted; "not known yet" for a bare unknown and "no candidates" once the scan ended with none,
; centred; nothing while the scan runs with no hit or never ran. Every row finds the workspace again, since the reader and the
; status table may move it. In: TY_FRAME, TY_ROWS. Out: nothing. Destroys every register but IY.
try_cands:
	ld hl, 0
	ld (APP_STAGE_TAG), hl
	call ts_find
	ret c
	ld de, EG_SIZE
	add hl, de
	ld (TC_CB), hl
	push hl
	pop ix
	ld hl, tc_unknown
	ld a, (ix + CB_UNK)
	or a
	jr nz, tcd_text
	ld a, (ix + CB_COUNT)
	or a
	jr nz, tcd_rows
	ld a, (ix + CB_DONE)
	dec a
	ret nz
	ld hl, tc_none
tcd_text:
	ld de, TY_CUT
	call try_copy
	ld a, (TY_ROWS)
	ld c, a
	ld a, 5
	sub c
	srl a
	add a, c
	add a, 2
	ld b, a
	ld hl, TY_CUT
	jp tyf_ui_text_centered
tcd_rows:
	ld (TC_COUNT), a
	ld ix, (TY_FRAME)
	ld a, (ix + TYF_FIRST)
	ld (TC_AT), a
	ld a, (TY_ROWS)
	ld c, a
	add a, 2
	ld (TC_ROW), a
	ld a, 5
	sub c
	ld (TC_LEFT), a
tcd_loop:
	ld a, (TC_LEFT)
	or a
	ret z
	ld a, (TC_COUNT)
	ld hl, TC_AT
	cp (hl)
	ret z
	ret c
	call tcd_row
	ld hl, TC_AT
	inc (hl)
	ld hl, TC_ROW
	inc (hl)
	ld hl, TC_LEFT
	dec (hl)
	jr tcd_loop

; In: TC_AT the entry, TC_ROW its screen row. Draws the row.
tcd_row:
	call ts_find
	ret c
	ld de, EG_SIZE + CB_LIST
	add hl, de
	ld b, h
	ld c, l
	ld a, (TC_AT)
	ld e, a
	ld d, 0
	ld h, d
	ld l, e
	add hl, hl
	add hl, de
	add hl, bc
	ld e, (hl)
	inc hl
	ld d, (hl)
	inc hl
	ld a, (hl)
	ld (TC_K), a
	ld (TC_N), de
	ex de, hl
	ld de, TY_LABEL
	call tyf_label
	or a
	jr z, tcr_label
	xor a
	ld (TY_LABEL), a
tcr_label:
	ld hl, (TC_N)
	call tyf_store_get
	ld de, TY_RIGHT
	or a
	jr nz, tcr_plain
	ld a, b
	or a
	ld c, UI_FONT_CH_3F
	jr z, tcr_glyph
	cp 2
	jr nz, tcr_plain
	ld c, UI_FONT_CH_2717
tcr_glyph:
	ld a, c
	ld (de), a
	inc de
	ld a, UI_FONT_CH_20
	ld (de), a
	inc de
tcr_plain:
	ld a, UI_FONT_CH_2B
	ld (de), a
	inc de
	ld a, (TC_K)
	ld l, a
	ld h, 0
	call tyf_dec
	xor a
	ld (de), a
	ld hl, TY_RIGHT
	call tyf_room
	ld hl, TY_LABEL
	ld de, TY_CUT
	ld b, LIST_LABEL_MAX + 2
	call tyf_ui_truncate
	ld ix, (TY_FRAME)
	ld a, (ix + TYF_CUR)
	ld hl, TC_AT
	cp (hl)
	ld c, 0
	jr nz, tcr_draw
	inc c
tcr_draw:
	ld a, (TC_ROW)
	ld b, a
	ld hl, TY_CUT
	ld de, TY_RIGHT
	jp tyf_ui_list_row

; In: TY_BASE. Sets TY_UNBOUND to 1 when the scan's mark is up, which the draw of a goal reads, else 0.
try_scan_up:
	ld hl, (TY_BASE)
	ld de, EG_SIZE + CB_MARK
	add hl, de
	ld a, (hl)
	ld (TY_UNBOUND), a
	ret

; Puts the mark in TY_RIGHT over "N open" when TY_UNBOUND says it is up and a goal is on screen.
try_mark_text:
	ld a, (TY_GOAL)
	inc a
	ret z
	ld a, (TY_UNBOUND)
	or a
	ret z
	ld hl, TY_RIGHT
	ld (hl), UI_FONT_CH_2026
	inc hl
	ld (hl), 0
	ret

; The partial draws of the scan (screen_try_part.inc sends them here): A = TYP_TITLE to TYP_TITLE_ROW, TY_FRAME, TY_ROWS.
; The title's row is cleared and drawn again with the mark as the scan says, then the newest entry's row is drawn as try_cands
; draws it, or the list's rows are cleared and drawn again for an empty list.
try_scan_patch:
	sub TYP_TITLE - 1
	ld (TC_FLAGS), a
	rrca
	call c, try_title_patch
	ld a, (TC_FLAGS)
	and 4
	jr nz, tcd_new
	ld a, (TC_FLAGS)
	and 2
	ret z
	call tpp_area
	call tyf_ui_clear_rows
	jp try_cands

; The newest entry's row, which lies in the window. In: TY_FRAME, TY_ROWS. Destroys every register but IY.
tcd_new:
	call ts_find
	ret c
	ld de, EG_SIZE + CB_COUNT
	add hl, de
	ld a, (hl)
	ld (TC_COUNT), a
	dec a
	ld c, a
	ld b, 1
	jr tcd_go

; In: B = the rows to draw, C = the first entry, TY_FRAME, TY_ROWS. Draws the entries from C in their rows as try_cands does,
; up to the last one found. Destroys every register but IY.
tcd_part:
	push bc
	call ts_find
	pop bc
	ret c
	ld de, EG_SIZE + CB_COUNT
	add hl, de
	ld a, (hl)
	ld (TC_COUNT), a
tcd_go:
	ld a, c
	ld (TC_AT), a
	ld hl, (TY_FRAME)
	ld de, TYF_FIRST
	add hl, de
	sub (hl)
	ld hl, TY_ROWS
	add a, (hl)
	add a, 2
	ld (TC_ROW), a
	ld a, b
	ld (TC_LEFT), a
	jp tcd_loop

try_title_patch:
	ld ix, (TY_FRAME)
	ld l, (ix + 2)
	ld h, (ix + 3)
	ld (TY_NUM), hl
	ld a, (ix + TYF_GOAL)
	ld (TY_GOAL), a
	ld hl, 0
	ld (APP_STAGE_TAG), hl
	ld (TY_NOPEN), hl
	call ts_find
	ret c
	ld (TY_BASE), hl
	call tyf_eg_counts
	ld a, d
	ld (TY_NOPEN), a
	call try_scan_up
	xor a
	ld b, 1
	call tyf_ui_clear_rows
	call try_stage
	call try_mark_text
	jp try_title

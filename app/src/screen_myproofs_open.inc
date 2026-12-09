; In: E = the cursor's row; IX is not read and is destroyed. Out: A = SCR_PUSH, with scr_new the frame to push. The row's flags decide: an
; archived variable, in any state, pushes the notice TYT_ARCHIVED, a changed one TYT_LIBRARY, a damaged one TYT_DAMAGED and a
; foreign one TYT_OPEN_FOREIGN, each as a NOTICE_TRY frame; a sound one in RAM pushes KIND_TRY for its number with 0 in the stage byte, which
; Try never reads, after mp_large has written TV_LARGE. A status of fm pushes the error notice with it.
; mp_large writes TV_LARGE into MP_TABLE, at row 3's flags byte, so the table is dead from there until the next myp_enter.
; Stack, the stub's return address counted, interrupts off, the same on both OSes: 18 bytes for a sound row, with the formulas
; open or not, and 14 for a row that pushes a notice. Cost on the reference OS at 6 MHz, from tests/try_session/myp_open_cost.rs: a
; sound row 62,685 T-states with the formulas closed and 60,769 (ENTER) or 60,788 (F1) with them open, a notice 1,295 for an
; archived row, 1,332 changed, 1,353 damaged and 1,356 foreign. Through the shell, from tests/app_pages/myp_open_cost.rs, from the
; first instruction of scr_key to the first instruction of the blit of Try's first frame, less the interrupt handlers: 323,722 from
; this list against 205,553 for the same proof from the theorem screen, and CLEAR from Try to the list's frame 152,364.
myp_open:
	ld l, e
	ld h, 0
	add hl, hl
	add hl, hl
	ld de, MP_TABLE
	add hl, de
	push hl
	pop ix
	ld a, (ix + 2)
	ld b, TYT_ARCHIVED
	bit 2, a
	jr nz, mpo_notice
	and 3
	jr z, mpo_try
	ld b, TYT_LIBRARY
	dec a
	jr z, mpo_notice
	ld b, TYT_DAMAGED
	dec a
	jr z, mpo_notice
	ld b, TYT_OPEN_FOREIGN
mpo_notice:
	ld c, b
	ld b, NOTICE_TRY
	ld a, KIND_NOTICE
	jp tyf_push
mpo_try:
	ld l, (ix + 0)
	ld h, (ix + 1)
	push hl
	call mp_large
	pop hl
	or a
	jr nz, mpo_fail
	ld c, l
	push hl
	ld b, 0
	ld a, KIND_TRY
	call tyf_push
	pop hl
	ld a, h
	ld (scr_new + 3), a
	ld a, SCR_PUSH
	ret
mpo_fail:
	ld c, a
	ld b, NOTICE_ERROR
	ld a, KIND_NOTICE
	jp tyf_push

; In: HL = a theorem's number. Out: A = 0 and TV_LARGE 1 when fm refuses the assertion or its fit in the theorem screen's
; rows with THM_FM_LIMIT, else 0; or A = the status fm answered, with TV_LARGE as it was. Opens fm when it is not open. Destroys
; every register but IY.
mp_large:
	ld (MP_ENT), hl
	call tyf_fm_assertion
	cp THM_FM_NOT_OPEN
	jr nz, mpl_loaded
	call tyf_fm_open
	or a
	ret nz
	ld hl, (MP_ENT)
	call tyf_fm_assertion
mpl_loaded:
	cp THM_FM_LIMIT
	jr z, mpl_large
	or a
	ret nz
	ld a, b
	dec a
	jr z, mpl_fit
	ld l, a
	ld h, 0
	ld de, MR_COUNT
	call tyf_dec
	ld a, UI_FONT_CH_2E
	ld (de), a
	inc de
	xor a
	ld (de), a
	ld hl, MR_COUNT
	call tyf_ui_text_width
	ld a, l
	add a, 2
mpl_fit:
	ld e, a
	ld a, THM_WIDTH
	sub e
	ld d, a
	ld e, THM_WIDTH
	ld b, THM_ROWS
	call tyf_fm_fit
	cp THM_FM_LIMIT
	jr z, mpl_large
	or a
	ret nz
	ld (TV_LARGE), a
	ret
mpl_large:
	ld a, 1
	ld (TV_LARGE), a
	xor a
	ret

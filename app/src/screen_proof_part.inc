; The proof screen's partial draws (screen_proof.inc has the kind's header, screen_proof_draw.inc the full draw). A
; draw with scr_patch not 0 follows a key or an idle call of this screen that set it, so the frame buffer holds the
; frame this screen drew last, and leaves the frame buffer as a full draw would. scr_patch 1 is a move of the
; highlight or of the goal's scroll, whose notes the key left in PVW_NOTES: the screen row the old highlight was on
; (0 when the cursor was on the goal) and how the scroll changed (0 not at all, 1 by one row down the view, 2 by one
; row up). 2 is the busy mark, which the idle routine asks for. A move's draw writes, apart from the canvas and the far
; calls' memory (FAR_VARS, FM_SCRATCH when it draws a row), PVW_FRAME and PVW_OLD, PVW_ROWA when it draws a row,
; PVW_TEMP when that row is a subgoal's and PVW_RIGHT when it is the by row's; not the frame. The busy mark's draw
; writes PVW_RIGHT and FM_SCRATCH (the title's text and the label cut to its room). Every routine here may destroy AF BC DE HL and IX.

#ifdef LIBRARY
; In: HL = the frame, PVW_OLD the frame's position now.
proof_patched:
	ld hl, proof_block
	ld bc, PROOF_BLOCK_SIZE
	call app_stage_block
	ld a, (scr_patch)
	cp 2
	jr z, ppt_busy
	ld a, (PVW_NOTES)
	or a
	call nz, far_ui_invert_row
	ld a, (PVW_NOTES + 1)
	or a
	jr nz, ppt_scroll
	ld hl, (PVW_OLD + 2)
	ld a, h
	or l
	jr nz, ppt_highlight
	ld a, (PVW_OLD + 1)
	or a
	jr nz, ppt_marker
	ld a, (PVW_NOTES)
	or a
	jr nz, ppt_highlight
	ld a, 1
	ld b, a
	call far_ui_clear_rows
	ld hl, 0
	call proof_row_draw
	jr ppt_highlight
ppt_scroll:
	ld c, 0
	dec a
	jr z, ppt_shift
	inc c
ppt_shift:
	ld a, 1
	ld b, PVW_WINDOW
	call far_ui_shift_rows
	ld hl, (PVW_OLD + 2)
	ld a, (PVW_NOTES + 1)
	dec a
	jr nz, ppt_enter
	ld de, PVW_WINDOW - 1
	add hl, de
ppt_enter:
	call proof_row_draw
	ld hl, (PVW_OLD + 2)
	ld a, h
	or l
	jr nz, ppt_highlight
	ld a, (PVW_OLD + 1)
	or a
	jr z, ppt_highlight
ppt_marker:
	ld a, 1
	jp far_ui_marker
ppt_highlight:
	ld a, (PVW_OLD + 1)
	or a
	ret nz
	ld a, (PVW_G)
	ld l, a
	ld h, 0
	ld a, (PVW_OLD)
	ld e, a
	ld d, 0
	add hl, de
	inc hl
	call proof_row
	ret c
	jp far_ui_invert_row
ppt_busy:
	xor a
	ld b, 1
	call far_ui_clear_rows
	ld ix, (PVW_FRAME)
	ld l, (ix + 2)
	ld h, (ix + 3)
	call proof_mark
	ld (PVW_RIGHT), a
	call proof_busy_text
	ld hl, PVW_RIGHT
	jp proof_title

; In: HL = a display row inside the window. Draws it as the full draw does: a row of the goal, the by row or a
; subgoal's number and statement, without the highlight or the marker.
proof_row_draw:
	push hl
	call proof_row
	pop hl
	ret c
	ld (PVW_ROWA), a
	ld a, (PVW_G)
	ld e, a
	ld d, 0
	or a
	sbc hl, de
	jr c, prd_goal
	jp z, proof_by_row
	dec hl
	ld a, l
	ld (PVW_TEMP), a
	jp proof_sub_row
prd_goal:
	ld a, (PVW_INSTORE)
	or a
	jr z, prd_ellipsis
	ld e, 0FFh
	call far_fm_select
	ld de, (PVW_OLD + 2)
	ld hl, 1
	or a
	sbc hl, de
	ld a, (PVW_ROWA)
	ld b, a
	inc a
	ld c, a
	ld d, PVW_WIDTH
	ld e, PVW_GUTTER
	jp far_fm_draw
prd_ellipsis:
	ld a, (PVW_ROWA)
	ld b, a
	ld de, PVW_GUTTER
	jp proof_ellipsis
#endif

; The Try screen's key (screen_try.inc has the kind's header): the model's Proving::press with the search on and the finish
; off, over the frame's view and the cursor and first shown row of each view. A key that changes nothing the model draws
; answers SCR_STAY.
;
; In: A = the key, HL = the frame. Out: A = SCR_STAY, SCR_REDRAW, SCR_PUSH with the notice in scr_new, or SCR_POP.
; Destroys every register but IY. The keys are tested in the order arrows, Enter, CLEAR, F1, F4, F3, F2, F5, so the Candidates
; and Hyps views meet the view byte at the arrows of the Hyps view, at F2 and F3 (the Tree view leaves them alone), and at Enter
; and F1, which route on it as they did, each by one test.
;   CLEAR       the Hyps view goes back to Candidates; Candidates closes the session and pops.
;   F2          the other view, with a goal on screen.
;   arrows      in the Tree view screen_try_tree_move.inc's. Else the cursor of the view moves one row (Up, Down) or a page of
;               5 less the goal's rows (Left, Right), kept inside the rows (the hypotheses, whose count comes from eg_hyp, or the candidates found so far, the block's
;               CB_COUNT) and the first shown moved to show it, one routine (tya_go) over the frame's cursor byte and the byte
;               after it for both. The length is stored in TY_NHYPS, and the move's scr_patch is stored
;               (screen_try_part.inc): the old cursor's row when the first shown stays, else how far it moved. With no row
;               the key stays.
;   Enter, F1   Candidates view with a goal: Aply (screen_try_apply.inc). The Hyps view: Use (screen_try_step.inc). The Tree view: Go.
;   F3          with a goal, the notice "Auto".
;   F5          the Tree view, from either of the others with a goal or none (tyk_tree, screen_try_tree.inc); in the view it goes back to
;               Candidates, as CLEAR does. In the view F2 and F3 do nothing.
;   F4          Undo (screen_try_step.inc), goal or not, and the Tree view stays.

try_key:
	ld (TY_FRAME), hl
	push hl
	pop ix
	ld c, a
	ld a, (ix + TYF_OPEN)
	cp TYF_REPLAY
	jr c, tyk_live
	ld a, c
	cp KEY_CLEAR
	jr z, tyk_close
	ld a, (ix + TYF_OPEN)
	cp TYF_NOTICE
	jr nz, tyk_stay
	ld a, c
	cp KEY_F1
	jr z, tyk_close
	cp KEY_ENTER
	jr z, tyk_close
	jr tyk_stay
tyk_live:
	ld a, c
	ld b, (ix + TYF_VIEW)
	ld e, (ix + TYF_GOAL)
	or a
	jr z, tyk_stay
	cp KEY_ENTER
	jr c, tyk_arrow
	jr z, tyk_apply
	cp KEY_CLEAR
	jr z, tyk_clear
	cp KEY_F1
	jr z, tyk_apply
	cp KEY_F4
	jp z, tyk_undo
	cp KEY_F3
	jr z, tyk_auto
	cp KEY_F2
	jr z, tyk_view
	cp KEY_F5
	jp z, tyk_tree
tyk_stay:
	ld a, SCR_STAY
	ret
tyk_apply:
	ld a, b
	dec a
	jp z, tyk_use
	jp m, tyk_aply
	jp tyk_go
tyk_auto:
	ld a, TYT_AUTO
	inc e
	jr z, tyk_stay
	bit 1, b
	jr nz, tyk_stay
	jr tyk_notice
tyk_notice:
	ld c, a
	ld b, NOTICE_TRY
	ld a, KIND_NOTICE
	jp tyf_push
tyk_view:
	inc e
	jr z, tyk_stay
	bit 1, b
	jr nz, tyk_stay
	ld a, b
	xor 1
	jr tyk_set
tyk_clear:
	ld a, b
	or a
	jr z, tyk_close
	xor a
	ld (ix + TYF_BITS), a
tyk_set:
	ld (ix + TYF_VIEW), a
tyk_redraw:
	ld a, SCR_REDRAW
	ret
tyk_close:
	call ts_close
	ld a, SCR_POP
	ret
tyk_arrow:
	ld a, b
	or a
	jr z, tyk_cursor
	dec a
	jp nz, tyk_tree_arrow
	push bc
	call ts_find
	jr nc, tya_found
	pop bc
	jr tyk_stay
tya_found:
	ld (TY_BASE), hl
	xor a
	call tyf_eg_hyp
	pop hl
	cp EG_NO_SESSION
	jr z, tyk_stay
	ld a, b
	or a
	jr z, tyk_stay
	ld ix, (TY_FRAME)
	ld a, 5
	sub (ix + TYF_ROWS)
	ld e, a
	push de
	ld de, TYF_AT
	add ix, de
	pop de
	jr tya_go
tyc_none:
	ld a, SCR_STAY
	ret
tyk_cursor:
	push bc
	call ts_find
	jr nc, tyc_found
	pop bc
	jr tyc_none
tyc_found:
	ld de, EG_SIZE + CB_COUNT
	add hl, de
	ld b, (hl)
	pop hl
	ld a, b
	or a
	jr z, tyc_none
	ld ix, (TY_FRAME)
	ld a, 5
	sub (ix + TYF_ROWS)
	ld e, a
	push de
	ld de, TYF_CUR
	add ix, de
	pop de
tya_go:
	ld d, (ix + 0)
	ld a, l
	dec a
	jr z, tya_up
	dec a
	jr z, tya_down
	dec a
	jr z, tya_left
	ld a, d
	add a, e
	jr tya_cap
tya_down:
	ld a, d
	inc a
tya_cap:
	cp b
	jr c, tya_moved
	ld a, b
	dec a
	jr tya_moved
tya_up:
	ld a, d
	or a
	jr z, tya_moved
	dec a
	jr tya_moved
tya_left:
	ld a, d
	sub e
	jr nc, tya_moved
	xor a
tya_moved:
	cp d
	jp z, tyk_stay
	ld (ix + 0), a
	ld c, a
	ld a, b
	ld (TY_NHYPS), a
	ld b, (ix + 1)
	ld a, b
	add a, e
	ld h, a
	ld a, c
	cp b
	jr c, tya_top
	cp h
	jr c, tya_within
	sub e
	inc a
tya_top:
	ld (ix + 1), a
	ld h, 0
	sub b
	jr nc, tya_dir
	neg
	ld h, TYP_DOWN
tya_dir:
	cp e
	jr c, tya_scroll
	ld a, TYP_LIST
	jr tya_patch
tya_scroll:
	ld c, a
	ld a, d
	sub b
	bit 6, h
	jr nz, tya_back
	sub c
	jr c, tya_gone
	inc a
	jr tya_pack
tya_back:
	add a, c
	cp e
	jr nc, tya_gone
	inc a
	jr tya_pack
tya_gone:
	xor a
tya_pack:
	ld b, a
	ld a, c
	rlca
	rlca
	rlca
	rlca
	or h
	or b
	or TYP_SCROLL
	jr tya_patch
tya_within:
	ld a, d
	sub b
	inc a
tya_patch:
	ld (scr_patch), a
	jp tyk_redraw

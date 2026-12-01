; The proof screen's key (screen_proof.inc has the kind's header): the model's press of Proof, with the
; pending screen's rules while the idle routine has a phase left.

#ifdef LIBRARY
; In: A = the key, HL = the frame. Out: A = the action. While a phase is left CLEAR pops, LEFT and F2 go up (when
; the find has not run they are only counted in the high four bits of byte 8, for the idle routine to act on
; when it has) and every other key is dropped. Else UP, DOWN, ENTER, RIGHT, LEFT, F1, F2, F3 and CLEAR as the model.
; SCR_REDRAW exactly when the picture changes, with scr_patch 0.
proof_key:
	ld c, a
	cp KEY_CLEAR
	jr z, pky_pop
	push hl
	pop ix
	ld a, (PS_PHASE)
	or a
	jr nz, pky_pending
	ld a, c
	cp KEY_UP
	jp z, pky_move
	cp KEY_DOWN
	jp z, pky_move
	cp KEY_LEFT
	jr z, pky_left
	cp KEY_F2
	jr z, pky_left
	cp KEY_RIGHT
	jr z, pky_enter
	cp KEY_ENTER
	jr z, pky_enter
	cp KEY_F1
	jp z, pky_fold
	cp KEY_F3
	jp z, pky_thm
pky_stay:
	xor a
	ret
pky_pop:
	ld a, SCR_POP
	ret
pky_pending:
	ld a, c
	cp KEY_LEFT
	jr z, pky_left
	cp KEY_F2
	jr nz, pky_stay
pky_left:
	ld a, (ix + 4)
	or (ix + 5)
	or (ix + 6)
	jr z, pky_stay
	ld a, (ix + 11)
	and (ix + 12)
	and (ix + 13)
	inc a
	jr z, pky_ask
	call proof_left_write
	ld a, (PS_PHASE)
	ld b, a
	ld a, PH_FM
	ld (PS_PHASE), a
	ld a, b
	or a
	ld a, SCR_REDRAW
	ret z
	xor a
	ret
pky_ask:
	ld a, (ix + 8)
	add a, 10h
	jr c, pky_stay
	ld (ix + 8), a
	jr pky_stay

pky_enter:
	bit 0, (ix + 8)
	jr nz, pky_stay
	ld a, (ix + 7)
	ld e, a
	add a, a
	add a, e
	ld e, a
	ld d, 0
	ld hl, PS_PLACES
	add hl, de
	ld e, (ix + 4)
	ld d, (ix + 5)
	ld c, (ix + 6)
	ld a, e
	add a, 1
	ld (ix + 11), a
	ld a, d
	adc a, 0
	ld (ix + 12), a
	ld a, c
	adc a, 0
	ld (ix + 13), a
	ld a, (ix + 7)
	ld (ix + 14), a
	ld a, (hl)
	ld (ix + 4), a
	inc hl
	ld a, (hl)
	ld (ix + 5), a
	inc hl
	ld a, (hl)
	ld (ix + 6), a
	xor a
	ld (ix + 7), a
	ld a, (ix + 8)
	and 0F3h
	ld (ix + 8), a
	ld a, PH_FM
	ld (PS_PHASE), a
	ld a, SCR_REDRAW
	ret

pky_fold:
	ld a, (ix + 8)
	xor PS_FOLD
	or PS_MODE
	ld (ix + 8), a
	ld a, PH_FIT
	ld (PS_PHASE), a
	xor a
	ret

pky_thm:
	ld a, (PS_BY + 1)
	bit 7, a
	jp nz, pky_stay
	ld b, (ix + 1)
	ld a, (PS_BY)
	ld c, a
	ld a, KIND_THEOREM
	call screen_push_param
	ld a, (PS_BY + 1)
	ld (scr_new + 3), a
	ld a, SCR_PUSH
	ret

pky_move:
	ld a, (ix + 7)
	ld (PS_OLD), a
	ld a, (ix + 8)
	and 1
	ld (PS_OLD + 1), a
	ld l, (ix + 9)
	ld h, (ix + 10)
	ld (PS_OLD + 2), hl
	bit 0, (ix + 8)
	jr z, pmv_sub
	ld a, c
	cp KEY_UP
	jr z, pmv_goal_up
	ld de, PS_WINDOW
	add hl, de
	ld a, (PS_G)
	ld e, a
	ld d, 0
	or a
	sbc hl, de
	jr c, pmv_scroll
	jr z, pmv_scroll
	ld a, (PS_N)
	or a
	jr z, pmv_follow
	res 0, (ix + 8)
	jr pmv_follow
pmv_scroll:
	ld l, (ix + 9)
	ld h, (ix + 10)
	inc hl
	jr pmv_store
pmv_goal_up:
	ld a, h
	or l
	jr z, pmv_follow
	dec hl
pmv_store:
	ld (ix + 9), l
	ld (ix + 10), h
	jr pmv_follow
pmv_sub:
	ld a, c
	cp KEY_UP
	ld a, (ix + 7)
	jr nz, pmv_down
	or a
	jr nz, pmv_dec
	set 0, (ix + 8)
	jr pmv_follow
pmv_dec:
	dec a
	ld (ix + 7), a
	jr pmv_follow
pmv_down:
	inc a
	ld hl, PS_N
	cp (hl)
	jr nc, pmv_follow
	ld (ix + 7), a
pmv_follow:
	call proof_follow
	ld a, (ix + 7)
	ld hl, PS_OLD
	cp (hl)
	jr nz, pmv_moved
	ld a, (ix + 8)
	and 1
	inc hl
	cp (hl)
	jr nz, pmv_moved
	ld a, (ix + 9)
	inc hl
	cp (hl)
	jr nz, pmv_moved
	ld a, (ix + 10)
	inc hl
	cp (hl)
	jr nz, pmv_moved
	xor a
	ret
pmv_moved:
	ld a, SCR_REDRAW
	ret
#endif

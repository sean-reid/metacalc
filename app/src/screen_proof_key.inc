; The proof screen's key (screen_proof.inc has the kind's header): the model's press of Proof, with the
; pending screen's rules while the idle routine has a phase left.
; Interrupts are on at entry and exit. Stack, the return address counted: 2 bytes for CLEAR, 8 for F3 when the by row names
; an assertion, 4 for every other key on every path (the key pushes HL once; a helper called from it goes no deeper).
; Writes, from a settled view, nothing but what follows. UP and DOWN that move: PVW_OLD, PVW_NOTES, scr_patch and
; frame byte 7 (DOWN in the subgoals), 8 (UP onto the goal), 9 and 10 (the scroll); UP and DOWN that do not move,
; and every other key not named, nothing. ENTER or RIGHT, when the cursor is on a subgoal: frame bytes 4 to 8 and 11
; to 14, PVW_PHASE, and through proof_account PVW_COST and PVW_FLAGS (bits 1 and 2 cleared). LEFT or F2 away from the
; root: the bytes proof_left_write names (4 to 6, 8, 11 to 13 and 15), PVW_PHASE, PVW_COST and PVW_FLAGS as for ENTER.
; F1: frame byte 8, PVW_PHASE, PVW_COST and PVW_FLAGS (bit 2 set). F3 on a by row that names an assertion: scr_new.
; While a phase is left only LEFT and F2 write, and only when the frame's bytes 11 to 13 are known: proof_left_write's
; bytes and PVW_PHASE, not the account; with the parent unknown they add 1 to byte 8's high four bits, up to 15.

#ifdef LIBRARY
; In: A = the key, HL = the frame. Out: A = the action, SCR_POP for CLEAR, SCR_PUSH for F3 when the by row names an
; assertion. While a phase is left LEFT and F2 go up (when the find has not run they are only counted in the high four
; bits of byte 8, for the idle routine to act on when it has, up to 15) and every other key is dropped. Else UP, DOWN,
; ENTER, RIGHT, LEFT, F1, F2, F3 and CLEAR as the model. SCR_REDRAW exactly when the picture changes:
; UP and DOWN that move answer it with scr_patch 1. ENTER, RIGHT, LEFT and F2 that start an open answer SCR_STAY, since
; the old picture stays up until the open is slow (screen_proof.inc), and start the account at 0 (proof_account).
; F1 answers SCR_STAY: it sets the mode to refit, flips bit 1 of byte 8 and starts PH_FIT, whose idle call redraws; it
; sets bit 2 of PVW_FLAGS, so that no pending frame is drawn. At the root LEFT and F2 do nothing. Destroys AF BC DE HL IX.
proof_key:
	ld c, a
	cp KEY_CLEAR
	jr z, pky_pop
	push hl
	pop ix
	ld a, (PVW_PHASE)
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
	ld a, (PVW_PHASE)
	ld b, a
	ld a, PH_FM
	ld (PVW_PHASE), a
	ld a, b
	or a
	jr nz, pky_stay
	call proof_account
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
	ld hl, PVW_PLACES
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
	ld (PVW_PHASE), a
	call proof_account
	xor a
	ret

pky_fold:
	ld a, (ix + 8)
	xor PVW_FOLD
	or PVW_MODE
	ld (ix + 8), a
	ld a, PH_FIT
	ld (PVW_PHASE), a
	call proof_account
	set 2, (hl)
	xor a
	ret

pky_thm:
	ld a, (PVW_BY + 1)
	bit 7, a
	jp nz, pky_stay
	ld b, (ix + 1)
	ld a, (PVW_BY)
	ld c, a
	ld a, KIND_THEOREM
	call screen_push_param
	ld a, (PVW_BY + 1)
	ld (scr_new + 3), a
	ld a, SCR_PUSH
	ret

pky_move:
	ld a, (ix + 7)
	ld (PVW_OLD), a
	ld a, (ix + 8)
	and 1
	ld (PVW_OLD + 1), a
	ld l, (ix + 9)
	ld h, (ix + 10)
	ld (PVW_OLD + 2), hl
	bit 0, (ix + 8)
	jr z, pmv_sub
	ld a, c
	cp KEY_UP
	jr z, pmv_goal_up
	ld de, PVW_WINDOW
	add hl, de
	ld a, (PVW_G)
	ld e, a
	ld d, 0
	or a
	sbc hl, de
	jr c, pmv_scroll
	jr z, pmv_scroll
	ld a, (PVW_N)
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
	ld hl, PVW_N
	cp (hl)
	jr nc, pmv_follow
	ld (ix + 7), a
pmv_follow:
	call proof_follow
	ld a, (ix + 7)
	ld hl, PVW_OLD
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
	xor a
	ld (PVW_NOTES), a
	ld a, (PVW_OLD + 1)
	or a
	jr nz, pmn_scroll
	ld a, (PVW_G)
	ld l, a
	ld h, 0
	ld a, (PVW_OLD)
	ld e, a
	ld d, 0
	add hl, de
	inc hl
	inc hl
	ld de, (PVW_OLD + 2)
	or a
	sbc hl, de
	ld a, l
	ld (PVW_NOTES), a
pmn_scroll:
	ld l, (ix + 9)
	ld h, (ix + 10)
	ld de, (PVW_OLD + 2)
	or a
	sbc hl, de
	ld a, l
	or a
	jr z, pmn_done
	dec a
	ld a, 1
	jr z, pmn_done
	inc a
pmn_done:
	ld (PVW_NOTES + 1), a
	ld a, 1
	ld (scr_patch), a
	ld a, SCR_REDRAW
	ret
#endif

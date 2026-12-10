; The Try screen's token builder, on the data page beside the reader it calls (screen_try_goal.inc has the screen's side). It
; turns the goal's term into fm's tokens: the screen reaches it through the stub tyf_try_tokens and it calls lib_record,
; lib_read, lib_syntax, lib_conclusion, lib_shape and lib_symbol_counts directly.
;
; The term, as eg_resolve wrote it to TY_TERM (EG_ITEM), is the library's tree: a syntax index below 80h, a variable 80h
; plus its symbol id less the constants, and FFh and an id for an unbound unknown. The tokens come from the term in display
; order: the first symbol of the theorem's conclusion, then each syntax node's shape (lib_shape: 0 for a constant, else a
; child) read with the constants of the axiom's conclusion (lib_conclusion, its first symbol being the typecode). An
; unknown is the token FFh and its id is appended to the ids, so the ids are in the order of the tokens. A work stack in
; APP_BUF, from TY_STACK_TOP down, holds what is left to emit: a constant's symbol id below FDh or FFh for the next
; subterm of the term; the tokens grow up from TY_TOK and the two share the room. The tree is the term's bytes. A node's
; children come in the order of the axiom's hypotheses and the shape's k + 1 says where child k stands, so a shape that is
; not 1, 2, 3 in order (A. x ph) is expanded by tt_permute: each child a jump (FEh and the offset) to its start, found
; with the engine's arity table, under a seek (FDh and the offset) that leaves the term's cursor at the node's end. The
; workspace is read there, which no fm call has preceded.
;
; In: TY_NUM the theorem, TY_BASE the workspace, TY_TERM and TY_TLEN the term, not empty. Out: Z when the tokens are in
; TY_TOK, their end in TY_OUT, and TY_IDS holds the count of unknowns in its first byte, then one id each. NZ when the goal
; is to be the ellipsis row: a term that does not fit the room, a reader status, a conclusion of more than TY_CONC_MAX
; symbols, a shape of more than TY_SHAPE_MAX parts, one less than
; TY_CONC_MAX (the axiom's conclusion and shape are written to TY_CONC and TY_SHAPE, the room that follows TY_IDS in R, and
; lib_shape is given TY_SHAPE_MAX as its size, so it writes nothing past R; the
; longest of a syntax axiom is 14 symbols in ring, 8 in prop, pred and the fixture), parts that are not the conclusion's
; symbols after the typecode, a term that is not used up. A term of at most TY_TERM_ROOM bytes holds at most
; TY_IDS_MAX unknowns, so the ids never pass their room. Reads TY_VARS, the term and the workspace's arity table;
; writes TY_VARS, the part of APP_BUF between TY_TOK and TY_STACK_TOP, and R. The reader's calls come with the interrupt
; state and ports 5 and 7 as the caller had them and the builder changes none. The draw, the only caller, has them on
; in every draw but the first (metacalc.z80 calls scr_draw as the key or the idle left them). Destroys every register but
; IY. Stack, counted from the draw's entry as its tests count it, interrupts off, with the far stub's return address and
; the crossing's 4 bytes in it: at most 32 bytes, in the reader's read under tt_expand,
; on both OSes, since the reader is the same code; an interrupt taken adds the handler's frame, the stub OS handler's 4 bytes,
; up to 16 on the reference OS as forced in screen_dist.inc; neither is measured in this screen. The tokens and the work stack share the 238 bytes of APP_BUF, so a
; goal of 239 tokens is refused (238 are drawn with nothing pending, fewer with a deep work stack) where the model's
; caps hold 255: the calculator draws the ellipsis row and the model the goal. No goal of the replays of prop, pred or
; ring has more than 148 tokens or 153 bytes of term.
try_tokens:
	xor a
	ld (TY_IDS), a
	ld hl, (TY_NUM)
	call lib_record
	or a
	ret nz
	ld a, (lr_dclen)
	or a
	jp z, tt_fail
	ld bc, 1
	ld hl, (lr_dconc)
	ld a, (lr_dconc + 2)
	ld de, TY_TOK
	call lib_read
	or a
	ret nz
	ld hl, TY_TOK + 1
	ld (TY_OUT), hl
	call lib_symbol_counts
	or a
	ret nz
	ld a, b
	ld (TY_CONSTS), a
	ld hl, TY_TERM
	ld (TY_TP), hl
	ld bc, (TY_TLEN)
	add hl, bc
	ld (TY_TEND), hl
	ld hl, TY_STACK_TOP
	ld (TY_STK), hl
	ld a, $FF
	call tt_push
	ret nz
tt_loop:
	ld hl, (TY_STK)
	ld de, TY_STACK_TOP
	or a
	sbc hl, de
	jr z, tt_done
	add hl, de
	ld a, (hl)
	inc hl
	ld (TY_STK), hl
	cp $FF
	jr z, tt_child
	cp $FD
	jr nc, tt_jump
	call tt_emit
	ret nz
	jr tt_loop
tt_jump:
	ld c, a
	ld e, (hl)
	inc hl
	ld d, (hl)
	inc hl
	ld (TY_STK), hl
	ld (TY_TP), de
	ld a, c
	cp $FE
	jr z, tt_child
	jr tt_loop
tt_done:
	ld hl, (TY_TP)
	ld de, (TY_TEND)
	or a
	sbc hl, de
	ret
tt_child:
	ld hl, (TY_TP)
	ld de, (TY_TEND)
	or a
	sbc hl, de
	jr nc, tt_fail
	add hl, de
	ld a, (hl)
	inc hl
	ld (TY_TP), hl
	cp $80
	jr c, tt_syntax
	cp $FF
	jr z, tt_unknown
	sub $80
	ld hl, TY_CONSTS
	add a, (hl)
	jr c, tt_fail
	call tt_emit
	ret nz
	jr tt_loop
tt_syntax:
	call tt_expand
	ret nz
	jr tt_loop
tt_fail:
	or 1
	ret

; The unknown's id is the term's next byte: it joins the ids and the token is FFh.
tt_unknown:
	ld hl, (TY_TP)
	ld de, (TY_TEND)
	or a
	sbc hl, de
	jr nc, tt_fail
	add hl, de
	ld c, (hl)
	inc hl
	ld (TY_TP), hl
	ld hl, TY_IDS
	inc (hl)
	ld a, (hl)
	ld e, a
	ld d, 0
	add hl, de
	ld (hl), c
	ld a, $FF
	call tt_emit
	ret nz
	jp tt_loop

; In: A = a symbol id. Out: Z when it was added to the tokens, which keep clear of the work stack.
tt_emit:
	ld hl, (TY_OUT)
	ld de, (TY_STK)
	push af
	or a
	sbc hl, de
	jr nc, tt_full
	add hl, de
	pop af
	ld (hl), a
	inc hl
	ld (TY_OUT), hl
	xor a
	ret
tt_full:
	pop af
	or 1
	ret

; In: A = a byte. Out: Z when it is on the work stack, which keeps clear of the tokens.
tt_push:
	ld hl, (TY_STK)
	dec hl
	ld de, (TY_OUT)
	push af
	or a
	sbc hl, de
	jr c, tt_pfull
	add hl, de
	pop af
	ld (hl), a
	ld (TY_STK), hl
	xor a
	ret
tt_pfull:
	pop af
	or 1
	ret

; In: A = a syntax index. Pushes the parts of its shape, last first. Out: Z when it did.
tt_expand:
	ld (TY_SYN), a
	ld l, a
	ld h, 0
	call lib_syntax
	or a
	ret nz
	push hl
	call lib_record
	or a
	pop hl
	ret nz
	ld a, (lr_dclen)
	cp TY_CONC_MAX + 1
	jp nc, tt_fail
	ld de, TY_CONC
	call lib_conclusion
	or a
	ret nz
	ld a, b
	dec a
	ld (TY_CLEN), a
	ld a, (TY_SYN)
	ld l, a
	ld h, 0
	ld de, TY_SHAPE
	ld bc, TY_SHAPE_MAX
	call lib_shape
	or a
	ret nz
	ld a, (TY_CLEN)
	cp b
	jp nz, tt_fail
	call tt_order
	jr z, tt_parts
	jp tt_permute
tt_parts:
	ld a, b
	or a
	ret z
	dec b
	ld e, b
	ld d, 0
	ld hl, TY_SHAPE
	add hl, de
	ld a, (hl)
	or a
	jr nz, tt_kid
	ld hl, TY_CONC + 1
	add hl, de
	ld a, (hl)
	cp $FD
	jp nc, tt_fail
	jr tt_ppush
tt_kid:
	ld a, $FF
tt_ppush:
	push bc
	call tt_push
	pop bc
	ret nz
	jr tt_parts

; In: B = the parts of a shape in TY_SHAPE. Out: Z when its children come in the order of the term's
; subterms, which is when child k stands at the k-th place; TY_CLEN = the children. Destroys AF CD E HL.
tt_order:
	ld hl, TY_SHAPE
	ld c, b
	ld d, 0
	ld e, 0
to_loop:
	ld a, (hl)
	inc hl
	or a
	jr z, to_next
	inc d
	cp d
	jr z, to_next
	ld e, 1
to_next:
	dec c
	jr nz, to_loop
	ld a, d
	ld (TY_CLEN), a
	ld a, e
	or a
	ret

; In: B = the parts, TY_CLEN = the children, TY_TP just past the node's byte. The term holds the children in the
; order of the axiom's hypotheses and the shape says where each stands, so each is pushed as a jump to its
; start, last place first, under a seek to the node's end, which the node's parent finds the next subterm at.
; Out: Z when pushed. Destroys every register but IY.
tt_permute:
	ld a, b
	ld (TY_SYN), a
	ld hl, (TY_TP)
	ld (TY_KID0), hl
	ld a, (TY_CLEN)
	call tt_kidat
	ld a, $FD
	call tt_pushw
	ret nz
tp_loop:
	ld a, (TY_SYN)
	or a
	ret z
	dec a
	ld (TY_SYN), a
	ld e, a
	ld d, 0
	ld hl, TY_SHAPE
	add hl, de
	ld a, (hl)
	or a
	jr nz, tp_kid
	ld hl, TY_CONC + 1
	add hl, de
	ld a, (hl)
	cp $FD
	jp nc, tt_fail
	call tt_push
	ret nz
	jr tp_loop
tp_kid:
	dec a
	call tt_kidat
	ld a, $FE
	call tt_pushw
	ret nz
	jr tp_loop

; In: A = a marker, HL = an offset. Pushes the marker over the offset's low byte over its high byte, so the marker
; is popped first. Out: Z when pushed.
tt_pushw:
	push af
	ld a, h
	push hl
	call tt_push
	pop hl
	jr nz, tw_fail
	ld a, l
	push hl
	call tt_push
	pop hl
	jr nz, tw_fail
	pop af
	jp tt_push
tw_fail:
	pop af
	or 1
	ret

; In: A = k, TY_KID0. Out: HL = where child k of the node starts, the end of the node for its last child plus one.
; Destroys AF BC DE.
tt_kidat:
	ld hl, (TY_KID0)
	or a
	ret z
	ld b, a
tk_skip:
	push bc
	call tt_skip
	pop bc
	djnz tk_skip
	ret

; In: HL = the start of a subterm. Out: HL = its end. The arity of a syntax index is the engine's table in the
; workspace, which the draw's ts_find found and no fm call has come after. An unknown is two bytes. Destroys AF BC DE.
tt_skip:
	ld c, 1
tsk_next:
	ld a, (hl)
	inc hl
	cp $80
	jr nc, tsk_leaf
	push hl
	ld hl, (TY_BASE)
	ld de, EG_ARITY
	add hl, de
	ld e, a
	ld d, 0
	add hl, de
	ld a, (hl)
	pop hl
	add a, c
	dec a
	ld c, a
	jr tsk_more
tsk_leaf:
	inc a
	jr nz, tsk_one
	inc hl
tsk_one:
	dec c
tsk_more:
	ld a, c
	or a
	jr nz, tsk_next
	ret

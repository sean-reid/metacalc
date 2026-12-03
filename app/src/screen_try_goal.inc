; The Try screen's goal (screen_try_draw.inc has the order). try_facts asks the engine, try_goal turns the term into fm's
; statement.
;
; The term, as eg_resolve writes it, is the library's tree: a syntax index below 80h, a variable 80h plus its symbol id less
; the constants, and FFh and an id for an unbound unknown, which fm cannot hold, so a goal with one is drawn as the
; ellipsis. The tokens come from the term in display order: the first symbol of the theorem's conclusion, then each syntax
; node's shape (lib_shape: 0 for a constant, else a child) read with the constants of the axiom's conclusion
; (lib_conclusion, its first symbol being the typecode). A work stack in APP_BUF, from TY_STACK_TOP down, holds what is left
; to emit: a constant's symbol id below FDh or FFh for the next subterm of the term; the tokens grow up from TY_TOK and the two
; share the room. The tree is the term's bytes. A node's children come in the order of the axiom's hypotheses and the
; shape's k + 1 says where child k stands, so a shape that is not 1, 2, 3 in order (A. x ph) is expanded by tt_permute:
; each child a jump (FEh and the offset) to its start, found with the engine's arity table, under a seek (FDh and the
; offset) that leaves the term's cursor at the node's end. The workspace is read there, which no fm call has preceded.
; A term that does not fit the room, a shape the reader refuses, one whose parts are not the conclusion's symbols after the
; typecode, a term that is not used up and any fm status make the goal the ellipsis row.

; Out: TY_NOPEN, TY_NHYPS, and for a goal TY_TERM, TY_TLEN, which is 0 when there is no term to draw, else for no goal
; TY_UNBOUND. Destroys every register but IY.
try_facts:
	ld ix, (TY_BASE)
	call eg_counts
	ld a, d
	ld (TY_NOPEN), a
	ld ix, (TY_BASE)
	xor a
	call eg_hyp
	ld a, b
	ld (TY_NHYPS), a
	ld a, (TY_GOAL)
	cp $FF
	jr z, tf_none
	ld ix, (TY_BASE)
	call eg_goal
	or a
	ret nz
	ld e, (hl)
	inc hl
	ld d, (hl)
	ex de, hl

; In: HL = a term's offset (a goal entry's first word, or what eg_hyp answers), TY_BASE. Out: A = 0 or a status,
; TY_TLEN, the bytes of the term in TY_TERM, 0 when it holds an unbound unknown. Destroys every register but IY.
try_term:
	ld de, TY_TERM
	ld bc, TY_TERM_ROOM
	ld ix, (TY_BASE)
	call eg_resolve
	or a
	ret nz
	ld (TY_TLEN), bc
	ld hl, TY_TERM
	ld a, $FF
	cpir
	ret nz
	ld hl, 0
	ld (TY_TLEN), hl
	ret
tf_none:
	ld ix, (TY_BASE)
	call eg_unbound
	ld a, b
	ld (TY_UNBOUND), a
	ret

; Builds fm's statement for the term, or makes the goal the ellipsis row. Destroys every register but IY.
try_goal:
	ld hl, (TY_TLEN)
	ld a, h
	or l
	ret z
	call try_tokens
	call z, try_put
	ret z
	ld hl, 0
	ld (TY_TLEN), hl
	inc l
	ld a, l
	ld (TY_ROWS), a
	ret

; Out: Z when the tokens are in TY_TOK, their count TY_OUT less TY_TOK. Destroys every register but IY.
try_tokens:
	ld hl, (TY_NUM)
	ld de, FM_SCRATCH
	call tyf_lib_conclusion
	or a
	ret nz
	ld a, (FM_SCRATCH)
	ld hl, TY_TOK
	ld (hl), a
	inc hl
	ld (TY_OUT), hl
	call eg_lib_symbol_counts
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
	call tyf_lib_syntax
	or a
	ret nz
	ld de, FM_SCRATCH
	call tyf_lib_conclusion
	or a
	ret nz
	ld a, b
	cp 128
	jr nc, tt_fail
	dec a
	ld (TY_CLEN), a
	ld a, (TY_SYN)
	ld l, a
	ld h, 0
	ld de, FM_SCRATCH + 128
	call tyf_lib_shape
	or a
	ret nz
	ld a, (TY_CLEN)
	cp b
	jr nz, tt_fail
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
	ld hl, FM_SCRATCH + 128
	add hl, de
	ld a, (hl)
	or a
	jr nz, tt_kid
	ld hl, FM_SCRATCH + 1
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

; In: B = the parts of a shape in FM_SCRATCH + 128. Out: Z when its children come in the order of the term's
; subterms, which is when child k stands at the k-th place; TY_CLEN = the children. Destroys AF CD E HL.
tt_order:
	ld hl, FM_SCRATCH + 128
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
	ld hl, FM_SCRATCH + 128
	add hl, de
	ld a, (hl)
	or a
	jr nz, tp_kid
	ld hl, FM_SCRATCH + 1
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
; workspace, which the draw's ts_find found and no fm call has come after. Destroys AF BC DE.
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
	dec c
tsk_more:
	ld a, c
	or a
	jr nz, tsk_next
	ret

; Empties fm's store, then puts the tokens and the tree and fits the statement to TY_FROWS rows of TY_FWIDTH pixels:
; sets TY_ROWS. Out: Z when done.
try_put:
	ld e, 0
	call tyf_fm_trim
	or a
	jr z, tp_reset
	call tyf_fm_drop
	cp THM_FM_NOT_OPEN
	jr nz, tp_dropped
	call tyf_fm_open
	or a
	ret nz
	call tyf_fm_drop
tp_dropped:
	or a
	ret nz
tp_reset:
	ld hl, (TY_OUT)
	ld de, TY_TOK
	or a
	sbc hl, de
	ld a, l
	ld (TY_NTOK), a
	ld b, h
	ld c, l
	ld hl, TY_TOK
	ld de, FM_SCRATCH
	ldir
	call try_tree
	ld a, (TY_NTOK)
	ld b, a
	ld hl, (TY_TLEN)
	call tyf_fm_put
	or a
	ret nz
	ld a, (TY_FROWS)
	ld b, a
	ld a, (TY_FWIDTH)
	ld d, a
	ld e, a
	call tyf_fm_fit
	or a
	ret nz
	ld a, (TY_FROWS)
	ld b, a
	ld a, (TY_FWIDTH)
	ld d, a
	call tyf_fm_clip
	or a
	ret nz
	ld a, b
	or a
	jr nz, tp_rows
	inc a
tp_rows:
	ld (TY_ROWS), a
	xor a
	ret

; Copies the term to the tree store after the length word fm_put writes. The spare page is mapped with interrupts off
; and no stack use, since the stack may lie in the page; interrupts and port 5 come back as they were.
try_tree:
	ld a, i
	jp pe, tr_on
	ld a, i
	jp pe, tr_on
	xor a
	jr tr_go
tr_on:
	ld a, 1
tr_go:
	di
	ld (TY_IFF), a
	in a, (5)
	ld (TY_P5), a
	ld bc, (TY_TLEN)
	ld hl, TY_TERM
	ld a, KERNEL_RAM_PAGE
	out (5), a
	ld de, (fv_tre)
	inc de
	inc de
	ldir
	ld a, (TY_P5)
	out (5), a
	ld a, (TY_IFF)
	or a
	ret z
	ei
	ret

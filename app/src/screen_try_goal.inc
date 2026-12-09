; The Try screen's goal (screen_try_draw.inc has the order). try_facts asks the engine, try_term empties fm's store and
; resolves the term, try_goal turns it into fm's statement: the tokens come from the data page's builder (try_build.inc
; has the term's form and the limits), try_put puts them and the tree.
;
; The term is written to TY_TERM, the engine's item buffer in the first bytes of FM_SCRATCH, up to TY_TERM_ROOM (192)
; bytes. Anything that does not go through to fm_fit and fm_clip, a term past that room, a refusal of the builder and any
; fm status, makes the goal the ellipsis row.

; Out: TY_NOPEN, TY_NHYPS, and for a goal TY_TERM, TY_TLEN, which is 0 when there is no term to draw, else for no goal
; TY_UNBOUND. Destroys every register but IY.
try_facts:
	call tyf_eg_counts
	ld a, d
	ld (TY_NOPEN), a
	xor a
	call tyf_eg_hyp
	ld a, b
	ld (TY_NHYPS), a
	ld a, (TY_GOAL)
	cp $FF
	jr z, tf_none
	call tyf_eg_goal
	or a
	ret nz
	ld e, (hl)
	inc hl
	ld d, (hl)
	ex de, hl

; In: HL = a term's offset (a goal entry's first word, or what eg_hyp answers), TY_BASE. Empties fm's store first, since
; opening fm reads the library through FM_SCRATCH, where the term goes. Out: A = 0 or a status, TY_TLEN, the bytes of
; the term in TY_TERM. Destroys every register but IY.
try_term:
	push hl
	call try_empty
	pop hl
	ret nz
	ld de, TY_TERM
	ld bc, TY_TERM_ROOM
	call tyf_eg_resolve
	or a
	ret nz
	ld (TY_TLEN), bc
	ret
tf_none:
	call tyf_eg_unbound
	or a
	jr z, tf_bound
	ld b, 1
tf_bound:
	ld a, b
	or a
	jr nz, tf_set
	ld ix, (TY_BASE)
	ld a, (ix + V_FIN)
	dec a
tf_set:
	ld (TY_UNBOUND), a
	ret

; Builds fm's statement for the term, or makes the goal the ellipsis row. Destroys every register but IY.
try_goal:
	ld hl, (TY_TLEN)
	ld a, h
	or l
	ret z
	call tyf_try_tokens
	call z, try_put
	ret z
	ld hl, 0
	ld (TY_TLEN), hl
	inc l
	ld a, l
	ld (TY_ROWS), a
	ret

; Empties fm's store, opening fm when it is not. Out: Z when done. Destroys every register but IY.
try_empty:
	ld e, 0
	call tyf_fm_trim
	or a
	ret z
	call tyf_fm_drop
	cp THM_FM_NOT_OPEN
	jr nz, te_dropped
	call tyf_fm_open
	or a
	ret nz
	call tyf_fm_drop
te_dropped:
	or a
	ret

; Puts the tokens and the tree and fits the statement to TY_FROWS rows of TY_FWIDTH pixels: sets TY_ROWS. The tree is
; copied before the tokens go over FM_SCRATCH, where the term lies. Out: Z when done.
try_put:
	ld hl, (TY_OUT)
	ld de, TY_TOK
	or a
	sbc hl, de
	ld a, l
	ld (TY_NTOK), a
	call try_tree
	ld a, (TY_NTOK)
	ld c, a
	ld b, 0
	ld hl, TY_TOK
	ld de, FM_SCRATCH
	ldir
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

; Copies the term to the tree store after the length word fm_put writes, and the unknowns' ids after it. The spare page is
; mapped with interrupts off and no stack use, since the stack may lie in the page; interrupts and port 5 come back as they
; were.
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
	ld a, (TY_IDS)
	or a
	jr z, tr_back
	ld c, a
	ld b, 0
	ld hl, TY_IDS + 1
	ldir
tr_back:
	ld a, (TY_P5)
	out (5), a
	ld a, (TY_IFF)
	or a
	ret z
	ei
	ret

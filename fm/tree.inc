; The tree reader, the node decoder and the shape lookups fm_nodes uses. tn_refill, which reads more
; of the tree, is fm/tn_refill.inc.

; out: Z with B = 0 for a syntax index and 1 for a variable or an unknown, DE = the index, the variable's
; symbol id or the unknown's number, for the next node of the tree; NZ with A = a status. Reads FM_SCRATCH again when it
; holds fewer than 2 bytes and more of the tree is left.
tn_next:
	ld a,(fv_tc)
	cp 2
	jr nc,tn_ready
	ld e,a
	ld d,0
	ld hl,(fv_tleft)
	or a
	sbc hl,de
	jr z,tn_ready
	call tn_refill
	ret nz
tn_ready:
	ld a,(fv_tc)
	or a
	jr z,tn_bad
	ld c,a
	ld hl,(fv_tp)
	call fm_tree_node
	jr nz,tn_bad
	ld (fv_tp),hl
	push de
	push bc
	ld a,(fv_tc)
	sub c
	ld e,a
	ld d,0
	ld a,c
	ld (fv_tc),a
	ld hl,(fv_tleft)
	or a
	sbc hl,de
	ld (fv_tleft),hl
	pop bc
	pop de
	xor a
	ret
tn_bad:
	ld a,FM_ERR_TREE
	or a
	ret

; in: HL = the next node byte, C = bytes left from HL, 1 to 255. out: Z with B = 0 for a syntax
; index and 1 for a variable, DE = the index or the variable's symbol id, HL past the node, C = bytes
; left; NZ with A = FM_ERR_TREE for no byte left or an escape byte with no second byte, with HL and
; C as they came in, and for an index past fv_ns or a symbol past fv_nsyms. A variable is the byte,
; or the escape and its second byte, plus fv_consts. In a put statement that holds an unknown the
; escape FFh is tnd_ff's (fm/unk_tree.inc): B = 1 and DE = the second byte, an unknown's number, with
; nothing added, and a second byte of FFh is refused as a cut off escape is.
fm_tree_node:
	ld a,c
	or a
	jr z,tn_bad
	ld a,(hl)
	cp $7F
	jr z,tnd_escape
	cp $FF
	jr z,tnd_escape
	inc hl
	dec c
	cp $80
	jr nc,tnd_inline
	ld e,a
	ld d,0
	jr tnd_axiom
tnd_escape:
	ld a,c
	cp 2
	jr c,tn_bad
	ld b,(hl)
	inc hl
	ld a,(hl)
	inc hl
	dec c
	dec c
	add a,127
	ld e,a
	ld d,0
	jr nc,tnd_wide
	inc d
tnd_wide:
	ld a,b
	cp $7F
	jr z,tnd_axiom
	jp tnd_ff
tnd_axiom:
	push hl
	ld hl,(fv_ns)
	or a
	sbc hl,de
	pop hl
	jr z,tn_bad
	jr c,tn_bad
	ld b,0
	xor a
	ret
tnd_inline:
	sub $80
tnd_symbol:
	ld e,a
	ld a,(fv_consts)
	add a,e
	jr c,tn_bad
	ld e,a
	ld d,0
	ld a,(fv_nsyms)
	cp e
	jr z,tn_bad
	jr c,tn_bad
	ld b,1
	xor a
	ret

; in: DE = a syntax index. out: HL = its shape in the copy, B = its length in bytes.
sh_find:
	ld hl,FM_SECOND+2
	add hl,de
	add hl,de
	ld e,(hl)
	inc hl
	ld d,(hl)
	inc hl
	ld c,(hl)
	inc hl
	ld b,(hl)
	ld hl,FM_SECOND
	add hl,de
	push hl
	ld h,b
	ld l,c
	or a
	sbc hl,de
	ld b,l
	pop hl
	ret

; in: HL = a shape, B = its length. out: C = its constants, D = its children.
sh_scan:
	ld c,0
	ld d,0
sc_loop:
	ld a,(hl)
	inc hl
	or a
	jr nz,sc_child
	inc c
	djnz sc_loop
	ret
sc_child:
	inc d
	djnz sc_loop
	ret

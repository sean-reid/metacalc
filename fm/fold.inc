; Folds: the pass that applies the fold flags of FM_FOLDS to the token records, and fo_node. The bodies
; of fm_fold (fold_body, fold_go) and fm_folded (folded_body) and the lookups under them (fo_find,
; fo_foldable, fo_table, fo_effective) sit in the canvas's padding: fm/fold_body.inc, fm/fold_go.inc,
; fm/folded_body.inc, fm/fo_find.inc, fm/fo_foldable.inc, fm/fo_table.inc and fm/fo_effective.inc.
;
; A fold flag per node row, in the same row as the node's FM_FIRST entry. A node is foldable when the
; node after it in its table is deeper. Of nested folded nodes only the outermost has an effect.
; The records of the selected statement hold the folds: a hidden token has width 0 and gap 0, the
; first token of a folded span is the ellipsis, marked in bit FM_ELLIPSIS of its flags byte, with
; the ellipsis width and the spacing of a variable. The pass runs when a flag changes and a
; routine needs the records, which the header's spare byte says.

; Applies the folds to the records if the header says they are stale. Destroys all but IX, IY.
fo_fresh:
	ld a,(fv_count)
	or a
	ret z
	call fm_hdr7
	ld a,(hl)
	and 1
	ret z
	ld (hl),0

; Rewrites width, gap and flags of every record of the selected statement from the symbols and the
; folds, the first token's gap against flags 0 as fm_assertion wrote it. With fv_unk set the loop is
; au_loop (fm/unk_apply.inc), which rewrites an unknown's records as its own.
fo_apply:
	call fo_table
	jr nz,ap_table
	ld a,$FF
	ld (fv_fa),a
	jr ap_start
ap_table:
	xor a
	ld (fv_ni),a
	call fo_find
ap_start:
	xor a
	ld (fv_prev),a
	ld (fv_ta),a
	ld a,(fv_count)
	ld b,a
	ld hl,(fv_tok)
	ld a,(fv_unk)
	or a
	jp nz,au_loop
ap_loop:
	ld a,b
	or a
	ret z
	ld a,(fv_ta)
	ld c,a
	ld a,(fv_fa)
	cp c
	jr z,ap_ell
	jr nc,ap_plain
	ld a,(fv_fb)
	cp c
	jr nc,ap_hide
	push bc
	push hl
	call fo_find
	pop hl
	pop bc
	jr ap_loop
ap_plain:
	ld e,(hl)
	ld d,FM_SYMF>>8
	ld a,(de)
	and $0F
	ld c,a
	dec d
	ld a,(de)
	call ap_put
	jr ap_next
ap_ell:
	ld c,FM_PAD_VAR | (1<<FM_ELLIPSIS)
	ld a,(fv_ew)
	call ap_put
	jr ap_next
ap_hide:
	ld e,(hl)
	ld d,FM_SYMF>>8
	ld a,(de)
	and $0F
	ld c,a
	inc hl
	ld (hl),0
	inc hl
	ld (hl),0
	inc hl
	ld (hl),c
	inc hl
ap_next:
	ld a,(fv_ta)
	inc a
	ld (fv_ta),a
	dec b
	jr ap_loop

; in: the node in fv_fn. out: Z, or NZ with A = FM_ERR_INDEX when the table is not built or has no such node.
fo_node:
	call fo_table
	ld a,FM_ERR_INDEX
	jr z,fn_bad
	ld a,(fv_fn)
	ld hl,fv_tcnt
	cp (hl)
	ld a,FM_ERR_INDEX
	jr nc,fn_bad
	xor a
	ret
fn_bad:
	or a
	ret

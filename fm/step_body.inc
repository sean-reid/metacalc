; Sits at the head of the draw page, below the far call (app/src/page_draw.inc); fm/fm.z80 includes it when there is no page head.

; in: E = a node, D = 0 the parent, 1 the first child, 2 the next sibling, 3 the previous sibling
step_body:
	call fm_need
	jp nz,fm_fail
	ld a,d
	cp 4
	ld a,FM_ERR_BAD
	jp nc,fm_fail
	ld a,d
	ld (fv_fm),a
	ld a,e
	ld (fv_fn),a
	call fo_node
	jp nz,fm_fail
	ld a,(fv_fn)
	ld de,2*FM_PLANE
	call fo_row
	ld c,(hl)
	ld a,(fv_fm)
	or a
	jr z,st_parent
	dec a
	jr z,st_child
	dec a
	jr z,st_next
	jr st_back
st_parent:
	ld a,c
	or a
	jr z,st_none
	dec c
st_back:
	ld a,(fv_fn)
	ld b,a
st_prev:
	ld a,b
	or a
	jr z,st_none
	dec b
	dec hl
	ld a,(hl)
	cp c
	jr z,st_found
	jr nc,st_prev
st_none:
	ld b,$FF
st_found:
	xor a
	jp fm_leave
st_child:
	ld a,(fv_fn)
	inc a
	ld b,a
	ld hl,fv_tcnt
	cp (hl)
	jr nc,st_none
	ld a,(fv_fn)
	ld de,2*FM_PLANE
	call fo_row
	inc hl
	ld a,(hl)
	cp c
	jr c,st_none
	jr z,st_none
	jr st_found
st_next:
	ld a,(fv_fn)
	ld b,a
st_after:
	inc b
	ld a,(fv_tcnt)
	cp b
	jr z,st_none
	inc hl
	ld a,(hl)
	cp c
	jr z,st_found
	jr nc,st_after
	jr st_none

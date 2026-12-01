; Sits in the padding of the head of the one byte form block ui_tw5 (ui/jumpblocks.inc).
; Holds fo_effective, cl_flag and ft_dirty.

; out: NZ when the selected statement is clipped, HL = the address of its header byte 7. Destroys AF.
cl_flag:
	call fm_hdr7
	bit FM_CLIPPED,(hl)
	ret

; Marks the selected statement's records stale, which also drops its line count and its clip. Destroys AF HL.
ft_dirty:
	call fm_hdr7
	ld (hl),1
	ret

; in: A = a node below the count. out: A = the node it is drawn as: itself, or the outermost folded
; node it is hidden inside. Keeps BC.
fo_effective:
	push bc
	ld c,a
	ld a,$FF
	ld (fv_m),a
	ld de,2*FM_PLANE
	xor a
	call fo_row
	push hl
	ld de,FM_PLANE
	add hl,de
	ex de,hl
	pop hl
	ld b,c
	ld c,0
ef_loop:
	ld a,(fv_m)
	inc a
	jr z,ef_free
	ld a,(fv_md)
	cp (hl)
	jr c,ef_next
	ld a,$FF
	ld (fv_m),a
ef_free:
	ld a,(de)
	or a
	jr z,ef_next
	ld a,c
	ld (fv_m),a
	ld a,(hl)
	ld (fv_md),a
ef_next:
	ld a,c
	cp b
	jr z,ef_end
	inc c
	inc hl
	inc de
	jr ef_loop
ef_end:
	ld a,(fv_m)
	inc a
	ld a,c
	jr z,ef_self
	ld a,(fv_m)
ef_self:
	pop bc
	ret

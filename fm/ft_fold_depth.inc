; Sits in the padding of the head of the one byte form block ui_tw1 (ui/jumpblocks.inc).

; Folds every foldable node of depth fv_fd the selected statement has not folded. out: A = 1 when a
; flag changed, else 0. Destroys all but IX and IY.
ft_fold_depth:
	xor a
	ld (fv_fchg),a
	call fo_table
	ld b,a
	ld hl,(fv_tb)
	ld de,2*FM_PLANE
	add hl,de
	ld a,(fv_fd)
	ld c,a
fd_loop:
	ld a,(hl)
	cp c
	jr nz,fd_next
	ld a,b
	cp 1
	jr z,fd_next
	inc hl
	ld a,(hl)
	dec hl
	cp c
	jr z,fd_next
	jr c,fd_next
	push hl
	ld de,FM_PLANE
	add hl,de
	ld a,(hl)
	or a
	jr nz,fd_seen
	ld (hl),1
	ld a,1
	ld (fv_fchg),a
fd_seen:
	pop hl
fd_next:
	inc hl
	djnz fd_loop
	ld a,(fv_fchg)
	ret

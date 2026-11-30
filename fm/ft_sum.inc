; Sits in the padding of the tail of the two byte form block ui_tv5 (ui/jumpblocks.inc).

; out: HL = the counted lines of statements fv_f0 to fv_f1 - 1 together. Destroys AF BC DE.
ft_sum:
	ld a,(fv_f0)
	ld e,a
	ld d,0
	ld hl,fv_rows
	add hl,de
	ld a,(fv_f1)
	sub e
	ld b,a
	ld de,0
fs_add:
	ld c,(hl)
	ld a,e
	add a,c
	ld e,a
	jr nc,fs_next
	inc d
fs_next:
	inc hl
	djnz fs_add
	ex de,hl
	ret

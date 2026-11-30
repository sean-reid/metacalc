; Sits in the padding of the tail of the one byte form block ui_tw6 (ui/jumpblocks.inc).
; Holds ft_deepest and rows_body.

; out: fv_fd = the deepest node of the tables of statements fv_f0 to fv_f1 - 1. Destroys all but
; IX and IY.
ft_deepest:
	xor a
	ld (fv_fd),a
	ld a,(fv_f0)
	ld (fv_fs),a
dp_stmt:
	ld a,(fv_fs)
	call sel_index
	call fo_table
	ld b,a
	ld hl,(fv_tb)
	ld de,2*FM_PLANE
	add hl,de
	ld a,(fv_fd)
	ld c,a
dp_loop:
	ld a,(hl)
	cp c
	jr c,dp_next
	ld c,a
dp_next:
	inc hl
	djnz dp_loop
	ld a,c
	ld (fv_fd),a
	ld hl,fv_fs
	inc (hl)
	ld a,(fv_f1)
	cp (hl)
	jr nz,dp_stmt
	ret

; in: D = width in pixels
rows_body:
	call fm_need
	jp nz,fm_fail
	ld a,d
	ld (fv_limit),a
	call fm_cached
	jr c,rb_done
	call fo_fresh
	xor a
	ld (fv_draw),a
	call fm_lay
	ld a,(fv_line)
rb_done:
	ld b,a
	xor a
	jp fm_leave

; In: A = a text's number. Builds the notice's title, line and second line from the strings below.
; Out: A = 0. Destroys AF BC DE HL.
try_notice_text:
	push af
	add a, a
	ld e, a
	ld d, 0
	ld hl, try_titles
	add hl, de
	ld e, (hl)
	inc hl
	ld d, (hl)
	ex de, hl
	ld de, NT_TITLE
	call try_copy
	pop af
	ld e, a
	add a, a
	add a, e
	add a, a
	ld e, a
	ld d, 0
	ld hl, try_lines
	add hl, de
	ld e, (hl)
	inc hl
	ld d, (hl)
	inc hl
	push hl
	ex de, hl
	ld de, NT_LINE
	call try_copy
	pop hl
	ld e, (hl)
	inc hl
	ld d, (hl)
	ex de, hl
	ld de, NT_MORE
	call try_copy
	xor a
	ret

; In: HL = a string, DE = where. Copies it and its 0.
try_copy:
	ld a, (hl)
	ld (de), a
	inc hl
	inc de
	or a
	jr nz, try_copy
	ret

try_titles:
	.dw try_prove, try_prove, try_prove, try_prove, try_prove
	.dw try_t_apply, try_t_undo
	.dw try_t_use, try_t_use, try_t_use, try_t_use
	.dw try_prove, try_prove, try_prove, try_prove
	.dw try_t_apply, try_t_apply, try_t_apply, try_t_apply, try_t_apply, try_t_apply, try_t_apply
	.dw try_t_use, try_t_apply
	.dw try_prove
	.dw try_t_delete, try_t_delete, try_t_delete, try_prove
try_lines:
	.dw try_axiom, tb_blank, tb_blank, try_large1, try_large2, tb_blank, try_syntax1, try_syntax2, tb_blank
	.dw try_memory, tb_blank, tb_blank, try_damaged1, try_damaged2, tb_blank
	.dw try_nocand, tb_blank, tb_blank
	.dw try_nothing, tb_blank, tb_blank, try_nomatch, tb_blank, tb_blank, try_distinct1, try_distinct2, tb_blank
	.dw try_big, tb_blank, tb_blank, try_refused, tb_blank, tb_blank
	.dw try_library1, try_library2, tb_blank, try_full1, try_full2, try_full3, try_other1, try_other2, tb_blank
	.dw try_failed1, try_failed2, try_failed3
	.dw try_nomatch, tb_blank, tb_blank, try_distinct1, try_distinct2, tb_blank, try_big, tb_blank, tb_blank, try_refused, tb_blank, tb_blank
	.dw try_notknown, tb_blank, tb_blank, try_unchecked1, try_unchecked2, tb_blank, try_barred, tb_blank, tb_blank
	.dw try_search1, try_search2, tb_blank, try_search1, try_search2, tb_blank
	.dw try_archived, tb_blank, tb_blank
	.dw try_archived, tb_blank, tb_blank, try_dforeign1, try_dforeign2, tb_blank, try_dchanged1, try_dchanged2, tb_blank
	.dw try_dforeign1, try_dforeign2, tb_blank

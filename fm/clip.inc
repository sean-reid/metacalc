; clip_scan, the walk under fm_clip, which cuts the selected statement to a number of lines with an
; ellipsis as Layout::clipped does in crates/mcui/src/fold.rs. fm_clip's body, clip_body, and clip_apply,
; which makes the cut, are fm/clip_body.inc and fm/clip_apply.inc.
;
; The model keeps the first pieces of the laid out statement and puts one ellipsis after them, the
; most pieces for which the lines still fit. The pieces before the ellipsis lie on the lines the
; statement already has, so one walk over the records finds the last visible token after which the
; ellipsis, placed as the next token, ends on a line within the limit. The record after it becomes
; the ellipsis and every later record is hidden, which leaves fm_rows and fm_draw nothing to know.
; Header byte 7 bit FM_CLIPPED marks the statement; a load, fm_fit or fm_open clear it.

; Walks the records of the selected statement against fv_kr lines of fv_limit pixels. in: fv_tok,
; fv_count, fv_kr, fv_limit and fv_ew, with the records fresh (fo_fresh has run). out: fv_kb = the
; record that becomes the ellipsis, fv_kp = the spacing flags of the visible token before it,
; fv_kn = the lines the cut statement takes. A hidden record has gap 0, a visible one at least 1.
; The cut at the start, an ellipsis alone, is the default and the answer when no token fits. It
; returns early with carry set when a token starts a line past fv_kr; the normal return leaves carry
; undefined.
; Destroys AF BC DE HL and writes fv_kl, fv_kc, fv_kp, fv_kn and fv_kb; it writes no record.
clip_scan:
	ld hl,(fv_tok)
	ld (fv_kb),hl
	xor a
	ld (fv_kl),a
	ld (fv_kp),a
	inc a
	ld (fv_kn),a
	ld a,(fv_count)
	ld b,a
ks_next:
	inc hl
	ld c,(hl)
	inc hl
	ld a,(hl)
	inc hl
	ld d,(hl)
	inc hl
	or a
	jr z,ks_skip
	ld e,a
	ld a,(fv_kl)
	or a
	jr z,ks_line
	ld a,e
	add a,c
	jr c,ks_line
	ld e,a
	ld a,(fv_kc)
	sub e
	jr c,ks_line
	ld (fv_kc),a
	jr ks_placed
ks_line:
	ld a,(fv_kl)
	inc a
	ld (fv_kl),a
	ld e,a
	ld a,(fv_kr)
	cp e
	ret c
	ld a,(fv_limit)
	sub c
	jr nc,ks_room
	xor a
ks_room:
	ld (fv_kc),a
ks_placed:
	ld a,b
	cp 2
	jr c,ks_skip
	ld a,d
	and $0F
	ld d,a
	ld c,FM_PAD_VAR
	call fm_gap
	ld a,(fv_ew)
	add a,e
	jr c,ks_wrap
	ld c,a
	ld a,(fv_kc)
	sub c
	jr c,ks_wrap
	ld a,(fv_kl)
	jr ks_take
ks_wrap:
	ld a,(fv_kr)
	ld c,a
	ld a,(fv_kl)
	cp c
	jr nc,ks_skip
	inc a
ks_take:
	ld (fv_kn),a
	ld a,d
	ld (fv_kp),a
	ld (fv_kb),hl
ks_skip:
	djnz ks_next
	ret

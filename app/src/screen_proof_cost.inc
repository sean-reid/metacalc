; The proof screen's busy account (screen_proof.inc has the kind's header): an estimate of the time an open or a refit
; has taken, kept in PVW_COST in units of PVW_UNIT T-states and made of the pinned cost of each idle call, never of a
; clock: interrupts are off through every call and the OS counters lose ticks (the tick spacing is in keys.inc).

#ifdef LIBRARY
; In: B = the token count of the statement just built, PVW_I its number, HL the tree's length for fm_put. Adds the
; tokens to PVW_TOK and keeps them for the node tables' estimate, in PVW_GTOK for the goal and over the statement's number
; in PVW_SUBS for a subgoal. Keeps BC and HL. Destroys AF DE.
proof_tokens:
	push hl
	ld hl, (PVW_TOK)
	ld e, b
	ld d, 0
	add hl, de
	ld (PVW_TOK), hl
	ld a, (PVW_I)
	or a
	ld hl, PVW_GTOK
	jr z, ptk_store
	dec a
	ld e, a
	ld hl, PVW_SUBS
	add hl, de
ptk_store:
	ld (hl), b
	pop hl
	ret

; In: A = PVW_PHASE, not 0. Out: HL = the estimated cost of the call that phase makes, in units of PVW_UNIT T-states.
; Destroys AF BC DE.
proof_estimate:
	cp PH_NODES
	jr z, pes_nodes
	cp PH_FIT
	jr z, pes_fit
	add a, a
	ld e, a
	ld d, 0
	ld hl, pes_costs - 2
	add hl, de
	ld e, (hl)
	inc hl
	ld d, (hl)
	ex de, hl
	ret
pes_costs:
	.dw PVW_C_FM, PVW_C_OPEN, PVW_C_WALK0, PVW_C_WALK, PVW_C_FIND, PVW_C_DROP, PVW_C_BUILD
pes_zero:
	ld hl, 0
	ret
pes_nodes:
	ld a, (PVW_I)
	ld hl, PVW_STORED
	cp (hl)
	jr nc, pes_zero
	ld c, a
	ld a, (PVW_INSTORE)
	ld b, a
	ld a, c
	or a
	jr nz, pes_sub
	ld a, b
	or a
	ld hl, PVW_GTOK
	jr nz, pes_tokens
pes_sub:
	sub b
	ld e, a
	ld d, 0
	ld hl, PVW_SUBS
	add hl, de
pes_tokens:
	ld l, (hl)
	ld h, 0
	jp proof_nodes_cost
pes_fit:
	ld a, (PVW_STORED)
	or a
	jr z, pes_zero
	jp proof_fit_cost

; In: HL = a statement's tokens. Out: HL = what fm_nodes costs on it: 10 units a token.
proof_nodes_cost:
	ld d, h
	ld e, l
	add hl, hl
	add hl, hl
	add hl, de
	add hl, hl
	ret

; Out: HL = what fm_fit_each costs on the store: 24 units a token of PVW_TOK, which wraps 16 bits past 2,730 tokens; fm's
; cap is 768.
proof_fit_cost:
	ld hl, (PVW_TOK)
	add hl, hl
	add hl, hl
	add hl, hl
	ld d, h
	ld e, l
	add hl, hl
	add hl, de
	ret
#endif

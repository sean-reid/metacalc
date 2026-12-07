; eg_finish: gives each unknown a proof closes with a variable. The rule, the states and the scratch
; are in the header of eg.z80. A leaf is the byte 80h + a variable's index, kept in EG_LENS.

FIN_DONE            .equ EG_TRAIL
FIN_TC              .equ EG_TRAIL + 113
FIN_OWN             .equ EG_TRAIL + 240
EG_MAX_DUMMY        .equ 52
EG_MAX_ASSIGNS      .equ 400
FS_SEARCH           .equ 1
FS_CHECK            .equ 2
FS_RECHECK          .equ 3

; in: IX = the workspace, A = 1 to start and 0 to go on, BC = the budget in visits (0 is 1).
; out: A = 0 with B = the unknowns left unbound and C = the verdict, EG_MORE, EG_SEARCH,
; EG_TOO_LARGE, EG_NO_SESSION or the reader's status. Destroys the rest but IY.
eg_finish:
	ld (EG_BASE),ix
	ld e,a
	ld a,(ix+V_STATE)
	cp EG_LIVE
	jp nz,ea_no_session
	ld a,b
	or c
	jr nz,ef_budget
	inc c
ef_budget:
	ld (ix+V_BUDGET),c
	ld (ix+V_BUDGET+1),b
	xor a
	ld (ix+V_SPENT),a
	ld (ix+V_SPENT+1),a
	inc a
	ld (ix+V_FACT),a
	ld a,e
	or a
	jr nz,ef_begin
	ld a,(ix+V_FSTATE)
	or a
	jr z,ef_begin
	call fin_frames
	ld a,(ix+V_FSTATE)
	cp FS_CHECK
	jr z,ef_check
	cp FS_RECHECK
	jr z,ef_recheck
	jp fs_head
ef_check:
	call eg_dv_on
	jp fs_result
ef_recheck:
	call eg_dv_on
	jp fr_result
ef_begin:
	xor a
	ld (ix+V_FSTATE),a
	ld (ix+V_FIN),a
	call fin_pairs
	jp nz,fin_leave
	call eg_unbound
	ld a,b
	or a
	jp z,fr_start
	call fin_tables
	jp nz,fin_leave
	call fin_save_done
	xor a
	ld (ix+V_FASSIGN),a
	ld (ix+V_FASSIGN+1),a
	ld (ix+V_FBACK),a
	ld (ix+V_FBACK+1),a
	ld (ix+V_FNEXT),a
	call fin_unbound_from
	ld (ix+V_FUNK),a
	ld (ix+V_FSTATE),FS_SEARCH

; The search at its head: the unknown V_FUNK and its next variable V_FNEXT, bit 7 for the second
; pass over the variables the theorem does not have.
fs_head:
	ld l,(ix+V_SPENT)
	ld h,(ix+V_SPENT+1)
	ld e,(ix+V_BUDGET)
	ld d,(ix+V_BUDGET+1)
	or a
	sbc hl,de
	jr c,fs_go
	ld a,EG_MORE
	jp fin_leave
fs_go:
	call fin_next_cand
	jp nz,fs_exhausted
	ld l,(ix+V_FASSIGN)
	ld h,(ix+V_FASSIGN+1)
	ld de,EG_MAX_ASSIGNS
	or a
	sbc hl,de
	ld a,EG_SEARCH
	jp z,fin_refuse
	add hl,de
	inc hl
	ld (ix+V_FASSIGN),l
	ld (ix+V_FASSIGN+1),h
	inc (ix+V_SPENT)
	jr nz,fs_bind
	inc (ix+V_SPENT+1)
fs_bind:
	ld a,(ix+V_FUNK)
	call fin_unk_ptr
	ld de,EG_LENS
	ld a,e
	add a,c
	ld e,a
	ld a,d
	adc a,0
	ld d,a
	ld (hl),e
	inc hl
	ld (hl),d
	xor a
	ld (ix+V_VISITS),a
	ld (ix+V_VISITS+1),a
	call fin_frames
	call eg_dv
fs_result:
	push af
	call fin_account
	pop af
	or a
	jr z,fs_fit
	cp EG_DISTINCT
	jr z,fs_misfit
	cp EG_MORE
	jp nz,fin_refuse
	ld (ix+V_FSTATE),FS_CHECK
	jp fin_leave
fs_misfit:
	ld a,(ix+V_FUNK)
	call fin_unk_ptr
	xor a
	ld (hl),a
	inc hl
	ld (hl),a
	ld (ix+V_FSTATE),FS_SEARCH
	jp fs_head
fs_fit:
	call eg_done_commit
	ld a,(ix+V_FUNK)
	inc a
	call fin_unbound_from
	jr nz,fr_start
	ld (ix+V_FUNK),a
	ld (ix+V_FNEXT),0
	ld (ix+V_FSTATE),FS_SEARCH
	jp fs_head
fs_exhausted:
	ld a,(ix+V_FUNK)
	call fin_prev_bound
	jr nz,fin_fail
	ld (ix+V_FUNK),c
	push af
	inc (ix+V_FBACK)
	jr nz,fs_taken
	inc (ix+V_FBACK+1)
fs_taken:
	call fin_restore_done
	pop af
	ld c,a
	push bc
	EG_PTR(FIN_OWN)
	call eg_setpos
	and (hl)
	pop bc
	ld d,0
	jr nz,fs_own
	ld d,$80
fs_own:
	ld a,c
	inc a
	or d
	ld (ix+V_FNEXT),a
	ld a,(ix+V_FUNK)
	call fin_unk_ptr
	xor a
	ld (hl),a
	inc hl
	ld (hl),a
	jp fs_head
fin_fail:
	call fin_restore_done

; The search is over: ends with the verdict in V_FIN, B and C set.
fin_end:
	xor a
	ld (ix+V_FSTATE),a
	call eg_unbound
	ld c,(ix+V_FIN)
	xor a
fin_leave:
	ld (ix+V_FACT),0
	ld (ix+V_TRAIL),0
	or a
	ret

; A refusal: EG_DONE and the bindings are as they were before the finish.
fin_refuse:
	push af
	call fin_restore_done
	call fin_unbind_all
	xor a
	ld (ix+V_FSTATE),a
	pop af
	jr fin_leave

; The recheck: every condition checked with nothing marked, a condition at a time under the budget.
fr_start:
	EG_PTR(EG_DONE)
	ld b,EG_DONE_SIZE
	xor a
fr_clear:
	ld (hl),a
	inc hl
	djnz fr_clear
	ld (ix+V_VISITS),a
	ld (ix+V_VISITS+1),a
	ld (ix+V_FSTATE),FS_RECHECK
	call fin_frames
	call eg_dv
fr_result:
	push af
	call fin_account
	pop af
	or a
	jr z,fr_clean
	cp EG_MORE
	jr z,fr_cut
	cp EG_DISTINCT
	jp nz,fin_refuse
	jr fin_end
fr_cut:
	jp fin_leave
fr_clean:
	ld (ix+V_FIN),1
	jr fin_end

; Starts a check: no frame held, the frame stack at its base, every condition from the first, and
; the visits of the slice counted from V_VISITS.
fin_frames:
	xor a
	ld (ix+V_FRAMES),a
	inc a
	ld (ix+V_TRAIL),a
	EG_PTR(EG_FRAMES)
	ld (ix+V_FSP),l
	ld (ix+V_FSP+1),h
	ld a,(ix+V_VISITS)
	ld (ix+V_LAST),a
	ld a,(ix+V_VISITS+1)
	ld (ix+V_LAST+1),a
	ret

; Resumes a cut check at the condition V_STEP.
eg_dv_on:
	jp dv_next

; Adds the visits made since the last call to V_SPENT. out: HL = V_SPENT. Destroys DE.
fin_account:
	ld l,(ix+V_VISITS)
	ld h,(ix+V_VISITS+1)
	ld e,(ix+V_LAST)
	ld d,(ix+V_LAST+1)
	ld (ix+V_LAST),l
	ld (ix+V_LAST+1),h
	or a
	sbc hl,de
	ld e,(ix+V_SPENT)
	ld d,(ix+V_SPENT+1)
	add hl,de
	jr nc,fa_sum
	ld hl,$FFFF
fa_sum:
	ld (ix+V_SPENT),l
	ld (ix+V_SPENT+1),h
	ret

; Called between two conditions of a metered check: counts the visits, zeroes V_VISITS in the
; recheck, and answers NZ when the budget is spent and a condition remains.
eg_dv_tick:
	call fin_account
	ld a,(ix+V_FSTATE)
	cp FS_RECHECK
	jr nz,dt_cmp
	xor a
	ld (ix+V_VISITS),a
	ld (ix+V_VISITS+1),a
	ld (ix+V_LAST),a
	ld (ix+V_LAST+1),a
dt_cmp:
	ld e,(ix+V_BUDGET)
	ld d,(ix+V_BUDGET+1)
	or a
	sbc hl,de
	jr c,dt_go
	ld a,(ix+V_STEP)
	cp (ix+V_NCOND)
	jr z,dt_go
	or 1
	ret
dt_go:
	xor a
	ret

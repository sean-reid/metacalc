; The engine's entries as the Try screen on page 4 calls them: one wrapper each, on the kernel's page, present where the
; screen's stubs (far_eg.inc) are. In and out as the entry's own in eg/eg.z80, except that IX is loaded from TY_BASE,
; which the caller holds current, and that IX is destroyed on return, since the far call that reached the wrapper does.
tyw_eg_start:
	ld ix, (TY_BASE)
	jp eg_start
tyw_eg_open:
	ld ix, (TY_BASE)
	jp eg_open
tyw_eg_replay:
	ld ix, (TY_BASE)
	jp eg_replay
tyw_eg_undo:
	ld ix, (TY_BASE)
	jp eg_undo
tyw_eg_save:
	ld ix, (TY_BASE)
	jp eg_save
tyw_eg_restore:
	ld ix, (TY_BASE)
	jp eg_restore
tyw_eg_apply:
	ld ix, (TY_BASE)
	jp eg_apply
tyw_eg_close:
	ld ix, (TY_BASE)
	jp eg_close
tyw_eg_log_start:
	ld ix, (TY_BASE)
	jp eg_log_start
tyw_eg_log_append:
	ld ix, (TY_BASE)
	jp eg_log_append
tyw_eg_log_screen:
	ld ix, (TY_BASE)
	jp eg_log_screen
tyw_eg_following:
	ld ix, (TY_BASE)
	jp eg_following
tyw_eg_goal:
	ld ix, (TY_BASE)
	jp eg_goal
tyw_eg_hyp:
	ld ix, (TY_BASE)
	jp eg_hyp
tyw_eg_counts:
	ld ix, (TY_BASE)
	jp eg_counts
tyw_eg_resolve:
	ld ix, (TY_BASE)
	jp eg_resolve
tyw_eg_unbound:
	ld ix, (TY_BASE)
	jp eg_unbound
tyw_eg_try:
	ld ix, (TY_BASE)
	jp eg_try
tyw_eg_row:
	ld ix, (TY_BASE)
	jp eg_row
tyw_eg_row_of:
	ld ix, (TY_BASE)
	jp eg_row_of
tyw_eg_finish:
	ld ix, (TY_BASE)
	jp eg_finish

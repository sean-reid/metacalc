; The Try page's routines as the entry page calls them: ts_close of the session, which every launch and putaway
; pays, the Try notice's text and the count of saved proofs Libraries shows, one stub each, in the Try page's far entry
; (pages.inc). The Try notice's stub is there only where APP_SCREENS is defined, as its routine is, and so is the count's.
FAR_TRY_ENTRY(ts_close, far_ts_close)
#ifdef APP_SCREENS
FAR_TRY_ENTRY(try_notice_text, far_try_notice_text)
FAR_TRY_ENTRY(ts_count, far_ts_count)
#endif

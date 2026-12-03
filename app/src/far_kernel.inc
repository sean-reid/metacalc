; The kernel page's routines as the entry page calls them, the kernel's reset, the Try notice's text and ts_close of the
; session: one stub each, in the kernel page's far entry (pages.inc). The check job, which calls the rest of the kernel,
; is on the kernel page. The Try notice's stub is there only where APP_SCREENS is defined, as its routine is.
FAR_KERNEL_ENTRY(kernel_reset, far_kernel_reset)
FAR_KERNEL_ENTRY(ts_close, far_ts_close)
#ifdef APP_SCREENS
FAR_KERNEL_ENTRY(try_notice_text, far_try_notice_text)
#endif

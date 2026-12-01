; The kernel page's routines as the entry page calls them, the kernel's, the Try notice's text and ts_close of the session: one stub each, in the kernel page's
; far entry (pages.inc).
FAR_KERNEL_ENTRY(kernel_init, far_kernel_init)
FAR_KERNEL_ENTRY(kernel_reset, far_kernel_reset)
FAR_KERNEL_ENTRY(kernel_verify, far_kernel_verify)
FAR_KERNEL_ENTRY(kernel_crc_begin, far_kernel_crc_begin)
FAR_KERNEL_ENTRY(kernel_crc_chunk, far_kernel_crc_chunk)
FAR_KERNEL_ENTRY(kernel_refs, far_kernel_refs)
FAR_KERNEL_ENTRY(ts_close, far_ts_close)
FAR_KERNEL_ENTRY(try_notice_text, far_try_notice_text)

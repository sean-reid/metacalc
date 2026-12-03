; The check job's routines as the entry page calls them: one stub each, in the kernel page's far
; entry (pages.inc). The job's other routines are called on its own page; check_counts, check_first and
; check_chunks have no caller and no far entry.
FAR_KERNEL_ENTRY(check_begin, far_check_begin)
FAR_KERNEL_ENTRY(check_crc_step, far_check_crc_step)
FAR_KERNEL_ENTRY(check_step, far_check_step)
FAR_KERNEL_ENTRY(check_end, far_check_end)

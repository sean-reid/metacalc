; The kernel's routines as the entry page calls them: one stub each, in the kernel page's far
; entry (pages.inc). The check job, which calls the rest, is on the kernel page.
FAR_KERNEL_ENTRY(kernel_reset, far_kernel_reset)

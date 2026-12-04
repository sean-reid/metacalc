; The kernel page's routines as the entry page calls them: the kernel's reset, one stub in the kernel page's far entry
; (pages.inc). The check job, which calls the rest of the kernel, is on the kernel page.
FAR_KERNEL_ENTRY(kernel_reset, far_kernel_reset)

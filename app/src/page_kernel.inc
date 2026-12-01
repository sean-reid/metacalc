; Code page 3, the kernel page: the proof kernel and nothing else. It calls nothing off the page
; and the entry page reaches it through the far entries of far_kernel.inc. Included at the app's
; page 3 by metacalc.z80; see pages.inc.
	APP_PAGE(PAGE_KERNEL)
#include "farcall.inc"
#define KERNEL_EMBEDDED
#include "kernel.z80"
#ifdef LIBRARY
	APP_PAGE_END(PAGE_KERNEL)
#else
	APP_PAGE_LAST(PAGE_KERNEL)
#endif

; Code page 3, the kernel page: the proof kernel and, in a build with CHECK_JOB defined, the check job
; after it. The kernel calls nothing off the page. The job calls the store on the entry page and the
; reader on the data page through the stubs of far_job.inc, and the entry page reaches both through
; the far entries of far_kernel.inc and far_check.inc. Included at the app's page 3 by
; metacalc.z80; see pages.inc.
	APP_PAGE(PAGE_KERNEL)
#include "farcall.inc"
#define KERNEL_EMBEDDED
#include "kernel.z80"
#ifdef CHECK_JOB
#undef FAR_DATA_ENTRY
#define FAR_DATA_ENTRY(real, stub) FAR_LABEL_TO_DATA(real, stub)
#include "far_job.inc"
#include "check.inc"
#endif
#ifdef LIBRARY
	APP_PAGE_END(PAGE_KERNEL)
#else
	APP_PAGE_LAST(PAGE_KERNEL)
#endif

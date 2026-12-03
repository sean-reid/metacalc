; Code page 3, the kernel page: the proof kernel, in a build with CHECK_JOB defined the check job after it, and the
; editor's engine (eg/) with the Try screen. The kernel calls nothing off the page. The job calls the store on the entry
; page and the reader on the data page through the stubs of far_job.inc, and the entry page reaches the kernel, the job
; and the session through the far entries of far_kernel.inc and far_check.inc. The engine reads the library through six
; stubs of this page, one for each reader entry it calls, which load IX and go through far_page2; EG_CALL loads IX again
; from EG_BASE. A screen on this page calls the engine directly, so the entry page has no stub for any engine entry.
; Included at the app's page 3 by metacalc.z80; see pages.inc. The Try screen is on the page only where APP_SCREENS is
; defined: metacalc.z80 defines it, and a build with no canvas and no formula drawer does not.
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
eg_lib_arities:
	FAR_JUMP_DATA(lib_arities)
eg_lib_assertion_count:
	FAR_JUMP_DATA(lib_assertion_count)
eg_lib_read:
	FAR_JUMP_DATA(lib_read)
eg_lib_record:
	FAR_JUMP_DATA(lib_record)
eg_lib_symbol_counts:
	FAR_JUMP_DATA(lib_symbol_counts)
eg_lib_syntax_count:
	FAR_JUMP_DATA(lib_syntax_count)
#define EG_READER_STUBS
eg_begin:
#include "eg/eg.z80"
eg_end:
#include "try_session.inc"
#ifdef APP_SCREENS
#include "screen_try.inc"
#endif
#ifdef LIBRARY
	APP_PAGE_END(PAGE_KERNEL)
#else
	APP_PAGE_LAST(PAGE_KERNEL)
#endif

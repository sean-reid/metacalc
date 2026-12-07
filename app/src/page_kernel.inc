; Code page 3, the kernel page: the proof kernel, in a build with CHECK_JOB defined the check job after it, and the
; editor's engine (eg/). The kernel calls nothing off the page. The job calls the store on the entry page and the reader
; on the data page through the stubs of far_job.inc, and the entry page reaches the kernel and the job through the far
; entries of far_kernel.inc and far_check.inc. The engine reads the library through seven stubs of this page, one for each
; reader entry it calls, which load IX and go through far_page2; EG_CALL loads IX again from EG_BASE. The Try screen and
; the session are on page 4: the screen reaches the engine through the wrappers of eg_wrappers.inc, one on this page
; for each entry it calls, present only where APP_SCREENS and LIBRARY are defined, which the screen's stubs of page 4
; (far_eg.inc) call. Included at the app's page 3 by metacalc.z80; see pages.inc.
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
eg_lib_typecodes:
	FAR_JUMP_DATA(lib_typecodes)
#define EG_READER_STUBS
eg_begin:
#include "eg/eg.z80"
eg_end:
#ifdef APP_SCREENS
#ifdef LIBRARY
#include "eg_wrappers.inc"
#endif
#endif
	APP_PAGE_FILL(PAGE_KERNEL)

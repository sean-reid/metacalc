; The second half of the image: the entry page is filled, page 1 holds only the cross-page call,
; page 2 holds the reader, page 3 the kernel and the check job and page 4 the cross-page call and the Try page's session
; (try_session.inc, by page_try.inc), with no screen since APP_SCREENS is not defined. A library, if the including file
; defines LIBRARY and appends one, starts at the page after; without one, the signature follows the last page.
	APP_PAGE_FILL(PAGE_ENTRY)
	APP_PAGE(PAGE_DRAW)
#include "farcall.inc"
	APP_PAGE_FILL(PAGE_DRAW)
	APP_PAGE(PAGE_DATA)
#include "farcall.inc"
#ifndef LIB_FONT_FINGERPRINT
#define LIB_FONT_FINGERPRINT 0
#endif
#define LIB_EMBEDDED
#include "lib/lib.z80"
#include "pw/pw.z80"
	APP_PAGE_FILL(PAGE_DATA)
#define CHECK_JOB
#include "page_kernel.inc"
#include "page_try.inc"

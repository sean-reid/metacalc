; Code page 4, the Try page: the far code and nothing else. Included at the app's page 4 by
; metacalc.z80; see pages.inc. It is the last code page. With a library the library's first chunk
; is on the next flash page. With none the signature follows in this page, which is padded to 928
; bytes, since the exporter refuses a last page that holds under 1024 with its signature.
	APP_PAGE(PAGE_TRY)
#include "farcall.inc"
#ifdef LIBRARY
	APP_PAGE_END(PAGE_TRY)
#else
	APP_PAGE_LAST(PAGE_TRY)
	.fill 4000h + 928 - $, 0
#endif

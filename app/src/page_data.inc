; Code page 2, the data page: the reader, the walk and, where APP_SCREENS and LIBRARY are defined, the Try screen's token
; builder (try_build.inc). None calls anything off the page. Its
; library constant UI_FONT_FINGERPRINT comes from the font on the draw page, which is assembled
; first. Included at the app's page 2 by metacalc.z80; see pages.inc.
	APP_PAGE(PAGE_DATA)
#include "farcall.inc"
#define LIB_EMBEDDED
#include "lib/lib.z80"
#include "pw/pw.z80"
#ifdef APP_SCREENS
#ifdef LIBRARY
#include "try_build.inc"
#endif
#endif
	APP_PAGE_FILL(PAGE_DATA)

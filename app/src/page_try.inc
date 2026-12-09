; Code page 4, the Try page: the session's two AppVars (try_session.inc), the walk of the symbol table and ts_count (try_walk.inc), the list of saved proofs (try_list.inc, with a library), the delete of one (try_delete.inc, with a library) and, where
; APP_SCREENS is defined, the Try screen (screen_try.inc and its includes) with its calls into the engine, stubs of far_eg.inc present with a library;
; the engine's wrappers they call are on the kernel page (eg_wrappers.inc). Included at the app's page 4 by
; metacalc.z80; see pages.inc. It is the last code page. With a library the library's first chunk is on the next flash
; page. With none the signature follows in this page, which is padded to 928 bytes.
	APP_PAGE(PAGE_TRY)
#include "farcall.inc"
#ifdef APP_SCREENS
#ifdef LIBRARY
#include "far_eg.inc"
#endif
#endif
#include "try_session.inc"
#include "try_walk.inc"
#ifdef APP_SCREENS
#ifdef LIBRARY
#include "try_list.inc"
#include "try_delete.inc"
#include "screen_myproofs.inc"
#endif
#include "screen_try.inc"
#ifdef LIBRARY
#if TYT_DEL_FOREIGN - TYT_DEL_ARCHIVED != 1
 .error "myp_del counts the delete notices from TYT_DEL_ARCHIVED"
#endif
#if TYT_DEL_CHANGED - TYT_DEL_FOREIGN != 1
 .error "myp_del counts the delete notices from TYT_DEL_ARCHIVED"
#endif
#endif
#endif
#ifdef LIBRARY
	APP_PAGE_END(PAGE_TRY)
#else
	APP_PAGE_LAST(PAGE_TRY)
; The exporter refuses a last page of under 1024 bytes with its signature, which this page is without a library.
#if $ > (4000h + 928)
 .error "the Try page is past 928 bytes with no library: the pad to the exporter's 1024 byte last page (928 and the 96 byte signature) has nothing left to add, so take the .fill out"
#endif
	.fill 4000h + 928 - $, 0
#endif

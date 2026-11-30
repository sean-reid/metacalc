; Code page 1, the draw page: the canvas and fm. fm calls the reader on the data page through the far
; entries of far_reader.inc, which the aliases name for the length of the page head, the canvas and fm
; includes, so that a routine of fm placed in the canvas's padding calls the reader the same way. The
; page carries the stubs of the nine routines fm calls and no more. Included at the app's page 1 by
; metacalc.z80; see pages.inc.
	APP_PAGE(PAGE_DRAW)
#define FM_AT_PAGE_HEAD
#define FAR_ALIASES
#define FAR_CUT
#include "far_reader.inc"
#undef FAR_ALIASES
#undef FAR_CUT
#include "fm/step_body.inc"
#define FAR_UNALIASES
#include "far_reader.inc"
#undef FAR_UNALIASES
#if $ > FAR_CALL
 .error "the code at the head of the draw page outgrew its 131 bytes"
#endif
#include "farcall.inc"
#if $ != far_table
 .error "the far entries are not at the same address on every page"
#endif
#define FAR_ON_DRAW
#undef FAR_DATA_ENTRY
#define FAR_DATA_ENTRY(real, stub) FAR_JUMP_DATA(real)
#define FAR_STUBS
#include "far_reader.inc"
#undef FAR_STUBS
#if $ != far_table_end
 .error "the far entries are not the same size on every page"
#endif
#define FM_EMBEDDED
#define UI_EMBEDDED
#define FAR_ALIASES
#define FAR_CUT
#include "far_reader.inc"
#undef FAR_ALIASES
#undef FAR_CUT
#include "ui.z80"
#if (UI_FONT_CH_39 - UI_FONT_CH_30) != 9
 .error "the digits 0 to 9 are not consecutive glyph codes"
#endif
#include "fm/fm.z80"
#define FAR_UNALIASES
#include "far_reader.inc"
#undef FAR_UNALIASES
#undef FAR_ON_DRAW
#undef FM_AT_PAGE_HEAD
	APP_PAGE_FILL(PAGE_DRAW)

; The x tables on aligned pages, with the code in the tails of three of them, and ut_rows.
; Pages indexed by x below 96, on consecutive pages: the room left in the byte, the high byte of
; the ONE form block for the shift, and the byte column. ui_toff is indexed by a glyph code: the
; low bytes of the offsets of the slots on its first page, the high bytes on the next.
#macro BYTES8(v)
	.db v,v,v,v,v,v,v,v
#endmacro
#macro SHIFTS(v)
	.db v,v+1,v+2,v+3,v+4,v+5,v+6,v+7
#endmacro
#macro FITS
	.db 8,7,6,5,4,3,2,1
#endmacro
#macro STEP8(v)
	.db v,v+8,v+16,v+24,v+32,v+40,v+48,v+56
#endmacro
#macro LOW32
	STEP8(0)
	STEP8(64)
	STEP8(128)
	STEP8(192)
#endmacro
#macro HIGH32(v)
	.fill 32,v
#endmacro
#macro PAGE(m)
	m
	m
	m
	m
	m
	m
	m
	m
	m
	m
	m
	m
#endmacro
	.fill (256-($&255))&255,0
ui_toff:
#if (ui_toff&255) != 0
 .error "ui_toff must be 256 byte aligned"
#endif
	LOW32
	LOW32
	LOW32
	LOW32
	LOW32
	LOW32
	LOW32
	LOW32
	HIGH32(0)
	HIGH32(1)
	HIGH32(2)
	HIGH32(3)
	HIGH32(4)
	HIGH32(5)
	HIGH32(6)
	HIGH32(7)
ui_tfit:
	PAGE(FITS)
ui_tfit_tail:
#include "rows.inc"
#include "tf_runb.inc"
#if ($-ui_tfit_tail) > 160
 .error "the code in the tail of the ui_tfit page outgrew its 160 bytes"
#endif
	.fill 160-($-ui_tfit_tail),0
ui_tblk:
	PAGE(SHIFTS(ui_vblk>>8))
ui_tblk_tail:
#include "clear.inc"
#include "range.inc"
#ifdef FM_EMBEDDED
#include "fm/ft_fits.inc"
#endif
#if ($-ui_tblk_tail) > 160
 .error "the code in the tail of the ui_tblk page outgrew its 160 bytes"
#endif
	.fill 160-($-ui_tblk_tail),0
ui_tcol:
	BYTES8(0)
	BYTES8(1)
	BYTES8(2)
	BYTES8(3)
	BYTES8(4)
	BYTES8(5)
	BYTES8(6)
	BYTES8(7)
	BYTES8(8)
	BYTES8(9)
	BYTES8(10)
	BYTES8(11)
ui_tcol_tail:
#include "rangeh.inc"
#ifdef FM_EMBEDDED
#include "fm/fy_window.inc"
#endif
#if ($-ui_tcol_tail) > 160
 .error "the code in the tail of the ui_tcol page outgrew its 160 bytes"
#endif
	.fill 160-($-ui_tcol_tail),0
#if ((ui_toff&255) != 0) || (((ui_toff+256)&255) != 0) || ((ui_tfit&255) != 0) || ((ui_tblk&255) != 0) || ((ui_tcol&255) != 0)
 .error "ui_toff, its high half, ui_tfit, ui_tblk and ui_tcol must each start a page"
#endif
#if (ui_toff+512) != ui_tfit
 .error "ui_tfit must follow the two ui_toff pages"
#endif
#if (ui_tblk-ui_tfit) != 256
 .error "the x tables must be consecutive pages"
#endif
#if (ui_tcol-ui_tblk) != 256
 .error "the x tables must be consecutive pages"
#endif
	.fill (32-($&31))&31,0
ut_rows:
#if (ut_rows&31) != 0
 .error "ut_rows must be 32 byte aligned"
#endif
#macro UT_ROW(r)
	.dw UI_FRAME+UI_STRIDE+(r*UI_ROW*UI_STRIDE)
	.db 1<<r,0
#endmacro
	UT_ROW(0)
	UT_ROW(1)
	UT_ROW(2)
	UT_ROW(3)
	UT_ROW(4)
	UT_ROW(5)
	UT_ROW(6)
	UT_ROW(7)

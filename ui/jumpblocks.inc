; The 16 shift blocks of 256 bytes at ui_vblk, with the code that sits in the padding of their heads and
; tails and in the empty block, and the hole before ui_vblk.
#ifdef FM_EMBEDDED
hole_before_vblk:
#include "fm/cu_prepare.inc"
#if ($-hole_before_vblk) > ((256-(hole_before_vblk&255))&255)
 .error "the code in the hole before ui_vblk outgrew it"
#endif
#endif
	.fill (256-($&255))&255,0
ui_vblk:
#if (ui_vblk&255) != 0
 .error "ui_vblk must be 256 byte aligned"
#endif
ui_tv0:	HEAD(0)
	jr ui_v0
#include "bllist.inc"
#ifdef FM_EMBEDDED
#include "fm/ap_put.inc"
#endif
#if ($-ui_tv0) > 128
 .error "the code in the head of the one byte form block ui_tv0 outgrew its 128 bytes"
#endif
	.fill (128-($&127))&127,0
ui_v0:	TAIL(0)
#if (ui_v0&255) != $80
 .error "a jump block's head must fit below its tail"
#endif
#if (ui_tv0-ui_vblk) != 0
 .error "one byte form block ui_tv0 is not at ui_vblk+0*256: a tail or head outgrew its 256 bytes"
#endif
#include "softkeys.inc"
#if ($-ui_tv0) > 256
 .error "the code in the tail of the one byte form block ui_tv0 outgrew its 256 bytes"
#endif
	.fill (256-($&255))&255,0
ui_tw1:	HEAD1(1)
	jr ui_w1
#include "bllast.inc"
#ifdef FM_EMBEDDED
#include "fm/ft_fold_depth.inc"
#endif
#if ($-ui_tw1) > 128
 .error "the code in the head of the one byte form block ui_tw1 outgrew its 128 bytes"
#endif
	.fill (128-($&127))&127,0
ui_w1:	TAIL1(1)
#if (ui_w1&255) != $80
 .error "a jump block's head must fit below its tail"
#endif
#if (ui_tw1-ui_vblk) != 256
 .error "one byte form block ui_tw1 is not at ui_vblk+1*256: a tail or head outgrew its 256 bytes"
#endif
#ifdef FM_EMBEDDED
#include "fm/select_body.inc"
#endif
#if ($-ui_tw1) > 256
 .error "the code in the tail of the one byte form block ui_tw1 outgrew its 256 bytes"
#endif
	.fill (256-($&255))&255,0
ui_tw2:	HEAD1(2)
	jr ui_w2
#ifdef FM_EMBEDDED
#include "fm/drop.inc"
#include "fm/fold_body.inc"
#if ($-ui_tw2) > 128
 .error "the code in the head of the one byte form block ui_tw2 outgrew its 128 bytes"
#endif
#endif
	.fill (128-($&127))&127,0
ui_w2:	TAIL1(2)
#if (ui_w2&255) != $80
 .error "a jump block's head must fit below its tail"
#endif
#if (ui_tw2-ui_vblk) != 512
 .error "one byte form block ui_tw2 is not at ui_vblk+2*256: a tail or head outgrew its 256 bytes"
#endif
#ifdef FM_EMBEDDED
#include "fm/tn_refill.inc"
#endif
#if ($-ui_tw2) > 256
 .error "the code in the tail of the one byte form block ui_tw2 outgrew its 256 bytes"
#endif
	.fill (256-($&255))&255,0
ui_tw3:	HEAD1(3)
	jr ui_w3
#ifdef FM_EMBEDDED
#include "fm/clip_apply.inc"
#endif
#if ($-ui_tw3) > 128
 .error "the code in the head of the one byte form block ui_tw3 outgrew its 128 bytes"
#endif
	.fill (128-($&127))&127,0
ui_w3:	TAIL1(3)
#if (ui_w3&255) != $80
 .error "a jump block's head must fit below its tail"
#endif
#if (ui_tw3-ui_vblk) != 768
 .error "one byte form block ui_tw3 is not at ui_vblk+3*256: a tail or head outgrew its 256 bytes"
#endif
#ifdef FM_EMBEDDED
#include "fm/fo_find.inc"
#endif
#if ($-ui_tw3) > 256
 .error "the code in the tail of the one byte form block ui_tw3 outgrew its 256 bytes"
#endif
	.fill (256-($&255))&255,0
ui_tw4:	HEAD1(4)
	jr ui_w4
#include "tf_copy.inc"
#ifdef FM_EMBEDDED
#include "fm/op_entry_ok.inc"
#endif
#if ($-ui_tw4) > 128
 .error "the code in the head of the one byte form block ui_tw4 outgrew its 128 bytes"
#endif
	.fill (128-($&127))&127,0
ui_w4:	TAIL1(4)
#if (ui_w4&255) != $80
 .error "a jump block's head must fit below its tail"
#endif
#if (ui_tw4-ui_vblk) != 1024
 .error "one byte form block ui_tw4 is not at ui_vblk+4*256: a tail or head outgrew its 256 bytes"
#endif
#ifdef FM_EMBEDDED
#include "fm/fold_go.inc"
#endif
#if ($-ui_tw4) > 256
 .error "the code in the tail of the one byte form block ui_tw4 outgrew its 256 bytes"
#endif
	.fill (256-($&255))&255,0
ui_tw5:	HEAD1(5)
	jr ui_w5
#ifdef FM_EMBEDDED
#include "fm/fo_effective.inc"
#endif
#if ($-ui_tw5) > 128
 .error "the code in the head of the one byte form block ui_tw5 outgrew its 128 bytes"
#endif
	.fill (128-($&127))&127,0
ui_w5:	TAIL1(5)
#if (ui_w5&255) != $80
 .error "a jump block's head must fit below its tail"
#endif
#if (ui_tw5-ui_vblk) != 1280
 .error "one byte form block ui_tw5 is not at ui_vblk+5*256: a tail or head outgrew its 256 bytes"
#endif
#ifdef FM_EMBEDDED
#include "fm/fm_lay.inc"
#endif
#if ($-ui_tw5) > 256
 .error "the code in the tail of the one byte form block ui_tw5 outgrew its 256 bytes"
#endif
	.fill (256-($&255))&255,0
ui_tw6:	HEAD1(6)
	jr ui_w6
#ifdef FM_EMBEDDED
#include "fm/nb_done.inc"
#endif
#if ($-ui_tw6) > 128
 .error "the code in the head of the one byte form block ui_tw6 outgrew its 128 bytes"
#endif
	.fill (128-($&127))&127,0
ui_w6:	TAIL1(6)
#if (ui_w6&255) != $80
 .error "a jump block's head must fit below its tail"
#endif
#if (ui_tw6-ui_vblk) != 1536
 .error "one byte form block ui_tw6 is not at ui_vblk+6*256: a tail or head outgrew its 256 bytes"
#endif
#ifdef FM_EMBEDDED
#include "fm/ft_deepest.inc"
#endif
#if ($-ui_tw6) > 256
 .error "the code in the tail of the one byte form block ui_tw6 outgrew its 256 bytes"
#endif
	.fill (256-($&255))&255,0
ui_tw7:	HEAD1(7)
	jr ui_w7
#ifdef FM_EMBEDDED
#include "fm/draw_body.inc"
#endif
#if ($-ui_tw7) > 128
 .error "the code in the head of the one byte form block ui_tw7 outgrew its 128 bytes"
#endif
	.fill (128-($&127))&127,0
ui_w7:	TAIL1(7)
#if (ui_w7&255) != $80
 .error "a jump block's head must fit below its tail"
#endif
#if (ui_tw7-ui_vblk) != 1792
 .error "one byte form block ui_tw7 is not at ui_vblk+7*256: a tail or head outgrew its 256 bytes"
#endif
#ifdef FM_EMBEDDED
#include "fm/cursor_body.inc"
#endif
#if ($-ui_tw7) > 256
 .error "the code in the tail of the one byte form block ui_tw7 outgrew its 256 bytes"
#endif
	.fill (256-($&255))&255,0
ui_hole:
#include "progress.inc"
#include "titlebar.inc"
#ifdef FM_EMBEDDED
#include "fm/fm_need.inc"
#endif
#if ($-ui_hole) > 256
 .error "the code in the empty block ui_hole outgrew its 256 bytes"
#endif
	.fill 256-($-ui_hole),0
ui_tv1:	HEAD(1)
	jr ui_v1
#include "tf_run.inc"
#if ($-ui_tv1) > 128
 .error "the code in the head of the two byte form block ui_tv1 outgrew its 128 bytes"
#endif
	.fill (128-($&127))&127,0
ui_v1:	TAIL(1)
#if (ui_v1&255) != $80
 .error "a jump block's head must fit below its tail"
#endif
#if (ui_tv1-ui_vblk) != 2304
 .error "two byte form block ui_tv1 is not at ui_vblk+9*256: a tail or head outgrew its 256 bytes"
#endif
#ifdef FM_EMBEDDED
#include "fm/fm_count.inc"
#endif
#if ($-ui_tv1) > 256
 .error "the code in the tail of the two byte form block ui_tv1 outgrew its 256 bytes"
#endif
	.fill (256-($&255))&255,0
ui_tv2:	HEAD(2)
	jr ui_v2
#include "tf_line.inc"
#if ($-ui_tv2) > 128
 .error "the code in the head of the two byte form block ui_tv2 outgrew its 128 bytes"
#endif
	.fill (128-($&127))&127,0
ui_v2:	TAIL(2)
#if (ui_v2&255) != $80
 .error "a jump block's head must fit below its tail"
#endif
#if (ui_tv2-ui_vblk) != 2560
 .error "two byte form block ui_tv2 is not at ui_vblk+10*256: a tail or head outgrew its 256 bytes"
#endif
#ifdef FM_EMBEDDED
#include "fm/fm_codes.inc"
#endif
#if ($-ui_tv2) > 256
 .error "the code in the tail of the two byte form block ui_tv2 outgrew its 256 bytes"
#endif
	.fill (256-($&255))&255,0
ui_tv3:	HEAD(3)
	jr ui_v3
#ifdef FM_EMBEDDED
#include "fm/ft_levels.inc"
#endif
#if ($-ui_tv3) > 128
 .error "the code in the head of the two byte form block ui_tv3 outgrew its 128 bytes"
#endif
	.fill (128-($&127))&127,0
ui_v3:	TAIL(3)
#if (ui_v3&255) != $80
 .error "a jump block's head must fit below its tail"
#endif
#if (ui_tv3-ui_vblk) != 2816
 .error "two byte form block ui_tv3 is not at ui_vblk+11*256: a tail or head outgrew its 256 bytes"
#endif
#include "tf_take.inc"
#if ($-ui_tv3) > 256
 .error "the code in the tail of the two byte form block ui_tv3 outgrew its 256 bytes"
#endif
	.fill (256-($&255))&255,0
ui_tv4:	HEAD(4)
	jr ui_v4
#ifdef FM_EMBEDDED
#include "fm/fm_clear.inc"
#endif
#if ($-ui_tv4) > 128
 .error "the code in the head of the two byte form block ui_tv4 outgrew its 128 bytes"
#endif
	.fill (128-($&127))&127,0
ui_v4:	TAIL(4)
#if (ui_v4&255) != $80
 .error "a jump block's head must fit below its tail"
#endif
#if (ui_tv4-ui_vblk) != 3072
 .error "two byte form block ui_tv4 is not at ui_vblk+12*256: a tail or head outgrew its 256 bytes"
#endif
#ifdef FM_EMBEDDED
#include "fm/fo_foldable.inc"
#endif
#if ($-ui_tv4) > 256
 .error "the code in the tail of the two byte form block ui_tv4 outgrew its 256 bytes"
#endif
	.fill (256-($&255))&255,0
ui_tv5:	HEAD(5)
	jr ui_v5
#ifdef FM_EMBEDDED
#include "fm/ft_reset.inc"
#endif
#if ($-ui_tv5) > 128
 .error "the code in the head of the two byte form block ui_tv5 outgrew its 128 bytes"
#endif
	.fill (128-($&127))&127,0
ui_v5:	TAIL(5)
#if (ui_v5&255) != $80
 .error "a jump block's head must fit below its tail"
#endif
#if (ui_tv5-ui_vblk) != 3328
 .error "two byte form block ui_tv5 is not at ui_vblk+13*256: a tail or head outgrew its 256 bytes"
#endif
#ifdef FM_EMBEDDED
#include "fm/ft_sum.inc"
#endif
#if ($-ui_tv5) > 256
 .error "the code in the tail of the two byte form block ui_tv5 outgrew its 256 bytes"
#endif
	.fill (256-($&255))&255,0
ui_tv6:	HEAD(6)
	jr ui_v6
#ifdef FM_EMBEDDED
#include "fm/clip_body.inc"
#endif
#if ($-ui_tv6) > 128
 .error "the code in the head of the two byte form block ui_tv6 outgrew its 128 bytes"
#endif
	.fill (128-($&127))&127,0
ui_v6:	TAIL(6)
#if (ui_v6&255) != $80
 .error "a jump block's head must fit below its tail"
#endif
#if (ui_tv6-ui_vblk) != 3584
 .error "two byte form block ui_tv6 is not at ui_vblk+14*256: a tail or head outgrew its 256 bytes"
#endif
#ifdef FM_EMBEDDED
#include "fm/fo_table.inc"
#endif
#if ($-ui_tv6) > 256
 .error "the code in the tail of the two byte form block ui_tv6 outgrew its 256 bytes"
#endif
	.fill (256-($&255))&255,0
ui_tv7:	HEAD(7)
	jr ui_v7
#ifdef FM_EMBEDDED
#include "fm/folded_body.inc"
#endif
#if ($-ui_tv7) > 128
 .error "the code in the head of the two byte form block ui_tv7 outgrew its 128 bytes"
#endif
	.fill (128-($&127))&127,0
ui_v7:	TAIL(7)
#if (ui_v7&255) != $80
 .error "a jump block's head must fit below its tail"
#endif
#if (ui_tv7-ui_vblk) != 3840
 .error "two byte form block ui_tv7 is not at ui_vblk+15*256: a tail or head outgrew its 256 bytes"
#endif
#include "tf_ell.inc"
#ifdef FM_EMBEDDED
#include "fm/fm_reader_status.inc"
#endif
#if ($-ui_tv7) > 256
 .error "the code in the tail of the two byte form block ui_tv7 outgrew its 256 bytes"
#endif
	.fill (256-($&255))&255,0
ui_vend:
#if (ui_vend-ui_vblk) != 4096
 .error "the jump blocks do not end at ui_vblk+16*256"
#endif

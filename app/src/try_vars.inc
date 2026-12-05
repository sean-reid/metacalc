; The Try screen's variables, shared by the screen on the Try page and the goal's token builder on the data page
; (try_build.inc). Both include this file; the guard lets the second pass over it assemble nothing.
#ifndef TRY_VARS_DECLARED
#define TRY_VARS_DECLARED

TY_R		.equ APP_STAGE_DATA
TY_R_END	.equ APP_STAGE + APP_STAGE_SIZE
TY_VARS		.equ TRY_VARS
TY_FRAME	.equ TY_VARS
TY_BASE		.equ TY_VARS + 2
TY_NUM		.equ TY_VARS + 4
TY_LOG		.equ TY_VARS + 6
TY_GOAL		.equ TY_VARS + 8
TY_NOPEN	.equ TY_VARS + 9
TY_NHYPS	.equ TY_VARS + 10
TY_UNBOUND	.equ TY_VARS + 11
TY_TLEN		.equ TY_VARS + 12
TY_ROWS		.equ TY_VARS + 14
TY_TP		.equ TY_VARS + 15
TY_TEND		.equ TY_VARS + 17
TY_OUT		.equ TY_VARS + 19
TY_STK		.equ TY_VARS + 21
TY_CONSTS	.equ TY_VARS + 23
TY_SYN		.equ TY_VARS + 24
TY_P5		.equ TY_VARS + 25
TY_IFF		.equ TY_VARS + 26
TY_NTOK		.equ TY_VARS + 27
TY_CLEN		.equ TY_VARS + 28
TY_FROWS	.equ TY_VARS + 29
TY_FWIDTH	.equ TY_VARS + 30
TY_INDENT	.equ TY_VARS + 31
TY_KID0		.equ TY_P5
TY_VARS_USED	.equ TY_VARS + 32
#if (TY_VARS_USED - TY_VARS) > TRY_VARS_SIZE
 .error "the Try screen's variables run past TRY_VARS_SIZE"
#endif
TY_TEXT		.equ APP_BUF
TY_TOP		.equ APP_TEXT + APP_TEXT_SIZE
TY_TOK		.equ APP_BUF
TY_STACK_TOP	.equ TY_TOP

TY_TERM		.equ EG_FIXED + 2
TY_TERM_ROOM	.equ EG_FIXED_SIZE - 2
TY_CONC_MAX	.equ 15
TY_IDS		.equ TY_R
TY_IDS_MAX	.equ 96
TY_CONC		.equ TY_IDS + 1 + TY_IDS_MAX
TY_SHAPE	.equ TY_CONC + TY_CONC_MAX
TY_SHAPE_MAX	.equ TY_CONC_MAX - 1
#if TY_SHAPE + TY_SHAPE_MAX > TY_R_END
 .error "the goal builder's ids, conclusion and shape do not fit R"
#endif
#if TY_IDS_MAX * 2 < TY_TERM_ROOM
 .error "a term of TY_TERM_ROOM bytes can hold more unknowns than TY_IDS_MAX"
#endif
#endif

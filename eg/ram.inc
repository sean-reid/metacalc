; The engine's memory: the workspace, which the caller places anywhere and passes in IX at every
; entry, and the fixed block, which lies in bank B.
;
; Every offset below is from the workspace base. A stored term, binding or heap top is an offset
; from the base, never an address, so the workspace can move between calls. Offset 0 holds the
; variables and no term starts there, so a binding of 0 is an unbound unknown.

EG_MAX_GOALS        .equ 96
EG_MAX_UNKNOWNS     .equ 255
EG_MAX_HEAP         .equ 1400
EG_MAX_CONDS        .equ 192
EG_MAX_FRAMES       .equ 32
EG_MAX_VISITS       .equ 2048
EG_MAX_SYNTAX       .equ 127
EG_MAX_VARS         .equ 127
EG_MAX_HYPS         .equ 32
EG_MAX_PAIRS        .equ 40
EG_ITEM_SIZE        .equ 192
EG_MAX_STEPS        .equ 96
EG_LOG_HEADER       .equ 16
EG_LOG_MAX          .equ EG_LOG_HEADER + (3 * EG_MAX_STEPS)
EG_GOAL_SIZE        .equ 7

; The workspace, in order. The first group is the session; it is what a refused step leaves as
; it was. Its last three tables, the arities, the hypotheses and the pairs, are set by eg_start and
; no step changes them; the rest, up to EG_ARITY, is what eg_save copies. The second group is
; scratch that every step may change. The third is the copy eg_save makes, EG_SNAP_SIZE bytes.
EG_VARS             .equ 0
EG_VARS_SIZE        .equ 100
EG_GOALS            .equ EG_VARS + EG_VARS_SIZE
EG_GOALS_SIZE       .equ EG_MAX_GOALS * EG_GOAL_SIZE
EG_UNK              .equ EG_GOALS + EG_GOALS_SIZE
EG_UNK_SIZE         .equ EG_MAX_UNKNOWNS * 3
EG_HEAP             .equ EG_UNK + EG_UNK_SIZE
EG_HEAP_SIZE        .equ EG_MAX_HEAP
EG_COND             .equ EG_HEAP + EG_HEAP_SIZE
EG_COND_SIZE        .equ EG_MAX_CONDS * 2
EG_DONE             .equ EG_COND + EG_COND_SIZE
EG_DONE_SIZE        .equ (EG_MAX_CONDS + 7) / 8
EG_ARITY            .equ EG_DONE + EG_DONE_SIZE
EG_ARITY_SIZE       .equ 128
EG_HYPS             .equ EG_ARITY + EG_ARITY_SIZE
EG_HYPS_SIZE        .equ EG_MAX_HYPS * 2
EG_PAIRS            .equ EG_HYPS + EG_HYPS_SIZE
EG_PAIRS_SIZE       .equ EG_MAX_PAIRS * 2
EG_PERSIST_SIZE     .equ EG_PAIRS + EG_PAIRS_SIZE
EG_TRAIL            .equ EG_PERSIST_SIZE
EG_TRAIL_SIZE       .equ 256
EG_FRAMES           .equ EG_TRAIL + EG_TRAIL_SIZE
EG_FRAMES_SIZE      .equ EG_MAX_FRAMES * 5
EG_RANK             .equ EG_FRAMES + EG_FRAMES_SIZE
EG_RANK_SIZE        .equ 128
EG_NEWDONE          .equ EG_RANK + EG_RANK_SIZE - EG_DONE_SIZE
EG_VSET             .equ EG_RANK + EG_RANK_SIZE
EG_VSET_SIZE        .equ 32
EG_LENS             .equ EG_VSET + EG_VSET_SIZE
EG_LENS_SIZE        .equ (EG_MAX_HYPS + 1) * 4
EG_SNAP             .equ EG_LENS + EG_LENS_SIZE
EG_SNAP_SIZE        .equ EG_ARITY
EG_SIZE             .equ EG_SNAP + EG_SNAP_SIZE

; The fixed block, in bank B: the base of the current call and the buffer lib_read fills.
EG_BASE             .equ EG_FIXED
EG_ITEM             .equ EG_FIXED + 2
#if EG_FIXED_SIZE != (2 + EG_ITEM_SIZE)
 .error "EG_FIXED_SIZE in ram_map.inc is not the base word and the item buffer"
#endif

; The variables, offsets from IX.
V_NGOAL             .equ 0
V_NUNK              .equ 1
V_HEAP              .equ 2
V_NCOND             .equ 4
V_NHYP              .equ 5
V_NPAIR             .equ 6
V_THEOREM           .equ 7
V_NSYN              .equ 9
V_NCONST            .equ 10
V_NOPEN             .equ 11
V_VISITS            .equ 12
V_FRAMES            .equ 14
V_TRAIL             .equ 15
V_STATE             .equ 16
V_MARK_GOAL         .equ 17
V_MARK_UNK          .equ 18
V_MARK_HEAP         .equ 19
V_MARK_COND         .equ 21
V_FOUND             .equ 22
V_PA                .equ 24
V_PB                .equ 30
V_PC                .equ 36
V_FSP               .equ 42
V_MODE              .equ 44
V_ITEM_OFF          .equ 45
V_TOFF              .equ 48
V_TLEN              .equ 51
V_NTREES            .equ 53
V_DCOUNT            .equ 54
V_OCC               .equ 55
V_BYTES             .equ 57
V_NESS              .equ 59
V_RETURN            .equ 60
V_TMP               .equ 62
V_BASE_ID           .equ 66
V_GOALID            .equ 67
V_STEP              .equ 68
V_PAIRCNT           .equ 69
V_SNAP              .equ 71
V_TRY               .equ 72
V_OCCID             .equ 73
V_SAVEF             .equ 74
V_SAVEFSP           .equ 75
V_FLOOR             .equ 77
V_MARK_NOPEN        .equ 78
V_MARK_ENTRY        .equ 79
V_WMODE             .equ 87
V_LEAF              .equ 88
V_ANUM              .equ 90
V_NEWG              .equ 92
V_PROV              .equ 93
V_SETP              .equ 95
V_CEG               .equ 97
V_NEED              .equ 98
V_RINDEX            .equ 99
; The finish's variables. Bytes 23, 86 and 94 are its own: the state of a finish in progress, a flag that
; is set only while eg_finish runs, and the verdict of the recheck. The others are scratch of eg_pass and
; eg_apply that no step touches between the first call of a finish and its last.
V_FSTATE            .equ 23
V_FACT              .equ 86
V_FIN               .equ 94
V_FUNK              .equ V_ITEM_OFF
V_FNEXT             .equ V_ITEM_OFF + 1
V_FDUM              .equ V_ITEM_OFF + 2
V_SPENT             .equ V_TOFF
V_FASSIGN           .equ V_TLEN
V_FNV               .equ V_NTREES
V_FBACK             .equ V_OCC
V_BUDGET            .equ V_BYTES
V_LAST              .equ V_ANUM
EG_LIVE             .equ $A5
EG_SNAP_SAVED       .equ 1
EG_SNAP_VALID       .equ 2
#if V_RINDEX + 1 > EG_VARS_SIZE
 .error "the engine's variables run past EG_VARS_SIZE"
#endif

; The base-relative accesses. EG_LHL and EG_LDE load the base; HL = base + offset, destroying DE.
#ifdef EG_FIXED_BASE
#macro EG_LHL(x)
	ld hl,EG_FIXED_BASE
#endmacro
#macro EG_LDE(x)
	ld de,EG_FIXED_BASE
#endmacro
#else
#macro EG_LHL(x)
	ld hl,(EG_BASE)
#endmacro
#macro EG_LDE(x)
	ld de,(EG_BASE)
#endmacro
#endif
#macro EG_PTR(off)
	EG_LHL(0)
	ld de,off
	add hl,de
#endmacro

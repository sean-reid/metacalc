#include "fm/ram.inc"

; The walk lies in the bytes of the spare page that fm's loads give up. Its caps: 255 goals, 31
; subgoals of one goal, 360 links, 192 references, 256 stack entries, 256 save markers and 112
; hypotheses of the theorem. The kernel's cap on save markers is 512 and the walk's 256 on purpose:
; a proof past the walk's checks and cannot be shown.
;
; Tables that only the walk and pw_find read lie in the bytes a load writes. In FM_TOKENS, 3,067 of
; its $C00 bytes:
PW_MAX_ENTRIES      .equ 256
PW_MAX_SAVED        .equ 256
PW_MAX_REFS         .equ 192
PW_MAX_GOALS        .equ 255
PW_MAX_LINKS        .equ 360
PW_MAX_SUBGOALS     .equ 31
PW_MAX_HYPS         .equ 112
PW_COLUMN           .equ 2 * PW_MAX_GOALS
PW_ENTRIES          .equ FM_TOKENS
PW_ENTRIES_SIZE     .equ PW_MAX_ENTRIES
PW_STARTS           .equ PW_ENTRIES + PW_ENTRIES_SIZE
PW_STARTS_SIZE      .equ 2 * PW_MAX_ENTRIES
PW_SAVED            .equ PW_STARTS + PW_STARTS_SIZE
PW_SAVED_SIZE       .equ PW_MAX_SAVED
PW_MEMO             .equ PW_SAVED + PW_SAVED_SIZE
PW_MEMO_SIZE        .equ 2 * PW_MAX_REFS
PW_MEMO_BITS        .equ PW_MEMO + PW_MEMO_SIZE
PW_MEMO_BITS_SIZE   .equ (PW_MAX_REFS + 7) / 8
PW_SIZES            .equ PW_MEMO_BITS + PW_MEMO_BITS_SIZE
PW_SIZES_SIZE       .equ 3 * PW_MAX_GOALS
PW_LSTART           .equ PW_SIZES + PW_SIZES_SIZE
PW_LSTART_SIZE      .equ PW_COLUMN
PW_LINKS            .equ PW_LSTART + PW_LSTART_SIZE
PW_LINKS_SIZE       .equ PW_MAX_LINKS
PW_TOKENS_USED      .equ PW_LINKS + PW_LINKS_SIZE - FM_TOKENS
RAM_WITHIN(FM_TOKENS, PW_TOKENS_USED, FM_TOKENS, FM_TOKENS + FM_TOKENS_SIZE, "the walk's tables in FM_TOKENS run past fm's token store")
RAM_DISJOINT(PW_ENTRIES, PW_ENTRIES_SIZE, PW_STARTS, PW_STARTS_SIZE, "PW_ENTRIES and PW_STARTS overlap")
RAM_DISJOINT(PW_STARTS, PW_STARTS_SIZE, PW_SAVED, PW_SAVED_SIZE, "PW_STARTS and PW_SAVED overlap")
RAM_DISJOINT(PW_SAVED, PW_SAVED_SIZE, PW_MEMO, PW_MEMO_SIZE, "PW_SAVED and PW_MEMO overlap")
RAM_DISJOINT(PW_MEMO, PW_MEMO_SIZE, PW_MEMO_BITS, PW_MEMO_BITS_SIZE, "PW_MEMO and PW_MEMO_BITS overlap")
RAM_DISJOINT(PW_MEMO_BITS, PW_MEMO_BITS_SIZE, PW_SIZES, PW_SIZES_SIZE, "PW_MEMO_BITS and PW_SIZES overlap")
RAM_DISJOINT(PW_SIZES, PW_SIZES_SIZE, PW_LSTART, PW_LSTART_SIZE, "PW_SIZES and PW_LSTART overlap")
RAM_DISJOINT(PW_LSTART, PW_LSTART_SIZE, PW_LINKS, PW_LINKS_SIZE, "PW_LSTART and PW_LINKS overlap")
#if PW_MAX_ENTRIES != $100
 .error "pw_push compares the high byte of the entry count: the stack holds 256 entries"
#endif
#if PW_MAX_SAVED != $100
 .error "pwp_saving compares the high byte of the saved count: 256 saved steps"
#endif
#if PW_MAX_SAVED > CAP_SAVED_ENTRIES
 .error "the walk's cap on save markers must not pass the kernel's"
#endif
#if (PW_MEMO_BITS & $FF) + PW_MEMO_BITS_SIZE > $100
 .error "the bit column's byte index is added to the low byte of its address"
#endif
#if PW_MAX_REFS > $100
 .error "the walk keeps a reference's number in a byte"
#endif

; The variables, the goal table's columns that pw_goal reads after fm's loads and the hypothesis
; ranks lie in FM_KEEP_LOW with the stack, and the two columns of the walk's cursor in FM_KEEP_HIGH:
; PW_SAVEB, 4 bytes for each save marker, the address of the first step of the entry it saves and
; the address of the marker; PW_FEND, 2 bytes for each goal, the address where its float arguments
; end. PW_BY lies over FM_SYMW and FM_SYMF.
PW_VARS             .equ FM_KEEP_LOW
PW_VARS_SIZE        .equ $80
PW_STEP             .equ PW_VARS + PW_VARS_SIZE
PW_STEP_SIZE        .equ PW_COLUMN
PW_BEGIN            .equ PW_STEP + PW_STEP_SIZE
PW_BEGIN_SIZE       .equ PW_COLUMN
PW_HYPK             .equ PW_BEGIN + PW_BEGIN_SIZE
PW_HYPK_SIZE        .equ PW_MAX_HYPS
PW_STACK_TOP        .equ FM_KEEP_LOW + FM_KEEP_LOW_SIZE
PW_STACK_ROOM       .equ $10
PW_BY               .equ FM_SYMS
PW_BY_SIZE          .equ PW_COLUMN
PW_SAVEB            .equ FM_KEEP_HIGH
PW_SAVEB_SIZE       .equ 4 * PW_MAX_SAVED
PW_FEND             .equ PW_SAVEB + PW_SAVEB_SIZE
PW_FEND_SIZE        .equ PW_COLUMN
#if PW_VARS & $FF
 .error "PW_VARS must be a multiple of $100: the sum of the variables ends at a page's start"
#endif
RAM_WITHIN(PW_VARS, PW_VARS_SIZE, FM_KEEP_LOW, FM_KEEP_LOW + FM_KEEP_LOW_SIZE, "PW_VARS runs past FM_KEEP_LOW")
RAM_WITHIN(PW_STEP, PW_STEP_SIZE, FM_KEEP_LOW, FM_KEEP_LOW + FM_KEEP_LOW_SIZE, "PW_STEP runs past FM_KEEP_LOW")
RAM_WITHIN(PW_BEGIN, PW_BEGIN_SIZE, FM_KEEP_LOW, FM_KEEP_LOW + FM_KEEP_LOW_SIZE, "PW_BEGIN runs past FM_KEEP_LOW")
RAM_WITHIN(PW_HYPK, PW_HYPK_SIZE, FM_KEEP_LOW, FM_KEEP_LOW + FM_KEEP_LOW_SIZE, "PW_HYPK runs past FM_KEEP_LOW")
RAM_WITHIN(PW_STACK_TOP - PW_STACK_ROOM, PW_STACK_ROOM, FM_KEEP_LOW, FM_KEEP_LOW + FM_KEEP_LOW_SIZE, "the stack's room runs past FM_KEEP_LOW")
RAM_DISJOINT(PW_VARS, PW_VARS_SIZE, PW_STEP, PW_STEP_SIZE, "PW_VARS and PW_STEP overlap")
RAM_DISJOINT(PW_STEP, PW_STEP_SIZE, PW_BEGIN, PW_BEGIN_SIZE, "PW_STEP and PW_BEGIN overlap")
RAM_DISJOINT(PW_BEGIN, PW_BEGIN_SIZE, PW_HYPK, PW_HYPK_SIZE, "PW_BEGIN and PW_HYPK overlap")
RAM_DISJOINT(PW_HYPK, PW_HYPK_SIZE, PW_STACK_TOP - PW_STACK_ROOM, PW_STACK_ROOM, "PW_HYPK runs into the stack's room")
RAM_WITHIN(PW_BY, PW_BY_SIZE, FM_SYMS, FM_SYMS + FM_SYMS_SIZE, "PW_BY runs past FM_SYMW and FM_SYMF")
RAM_WITHIN(PW_SAVEB, PW_SAVEB_SIZE, FM_KEEP_HIGH, FM_KEEP_HIGH + FM_KEEP_HIGH_SIZE, "PW_SAVEB runs past FM_KEEP_HIGH")
RAM_WITHIN(PW_FEND, PW_FEND_SIZE, FM_KEEP_HIGH, FM_KEEP_HIGH + FM_KEEP_HIGH_SIZE, "PW_FEND runs past FM_KEEP_HIGH")
RAM_DISJOINT(PW_SAVEB, PW_SAVEB_SIZE, PW_FEND, PW_FEND_SIZE, "PW_SAVEB and PW_FEND overlap")
RAM_DISJOINT(PW_VARS, PW_STACK_TOP - PW_VARS, FM_TOKENS, FM_TOKENS_SIZE, "the walk's kept bytes in FM_LOW overlap FM_TOKENS")
RAM_DISJOINT(PW_VARS, PW_STACK_TOP - PW_VARS, FM_SYMS, FM_SYMS_SIZE, "the walk's kept bytes in FM_LOW overlap FM_SYMW and FM_SYMF")
RAM_DISJOINT(PW_SAVEB, PW_FEND + PW_FEND_SIZE - PW_SAVEB, FM_TOKENS, FM_TOKENS_SIZE, "PW_SAVEB and PW_FEND overlap FM_TOKENS")
RAM_DISJOINT(PW_SAVEB, PW_FEND + PW_FEND_SIZE - PW_SAVEB, FM_SYMS, FM_SYMS_SIZE, "PW_SAVEB and PW_FEND overlap FM_SYMW and FM_SYMF")
RAM_DISJOINT(PW_BY, PW_BY_SIZE, FM_TOKENS, FM_TOKENS_SIZE, "PW_BY overlaps FM_TOKENS")

#define PW_NEXT 0
#macro PW_VAR(name, offset, size)
RAM_VAR(name, PW_VARS, offset, size, PW_VARS_SIZE, PW_NEXT, "the walk's variables overlap, leave a gap, or run past PW_VARS_SIZE")
#define PW_NEXT eval(offset + size)
#endmacro

; The mark, then the variables a walk keeps from one call to the next, then their sum. Only a
; mark that matches the sum lets a continue or a find act on what it finds.
PW_VAR(pv_mark, $00, 1)
PW_VAR(pv_stage, $01, 1)
PW_VAR(pv_tc, $02, 1)
PW_VAR(pv_lpage, $03, 1)
PW_VAR(pv_rpage, $04, 1)
PW_VAR(pv_dir, $05, 3)
PW_VAR(pv_len, $08, 3)
PW_VAR(pv_id, $0B, 2)
PW_VAR(pv_nhyps, $0D, 1)
PW_VAR(pv_nrefs, $0E, 2)
PW_VAR(pv_hyps, $10, 2)
PW_VAR(pv_refs, $12, 2)
PW_VAR(pv_proof, $14, 2)
PW_VAR(pv_pend, $16, 2)
PW_VAR(pv_pp, $18, 2)
PW_VAR(pv_hrem, $1A, 1)
PW_VAR(pv_hk, $1B, 2)
PW_VAR(pv_rank, $1D, 1)
PW_VAR(pv_ri, $1E, 2)
PW_VAR(pv_rp, $20, 2)
PW_VAR(pv_mp, $22, 2)
PW_VAR(pv_steps, $24, 2)
PW_VAR(pv_goals, $26, 1)
PW_VAR(pv_links, $27, 2)
PW_VAR(pv_total, $29, 3)
PW_VAR(pv_nstack, $2C, 2)
PW_VAR(pv_nsaved, $2E, 2)
PW_VAR(pv_sum, $30, 2)
PW_PERSIST          .equ pv_stage
PW_PERSIST_END      .equ pv_sum
#if (PW_PERSIST_END - PW_PERSIST) > $FF
 .error "the low byte of the end of the persistent variables must name it"
#endif
PW_RESULT           .equ pv_steps
PW_RESULT_SIZE      .equ 8
PW_CLEAR_SIZE       .equ PW_PERSIST_END - pv_steps

; Variables of one call.
PW_VAR(pv_sp, $32, 2)
PW_VAR(pv_p5, $34, 1)
PW_VAR(pv_p7, $35, 1)
PW_VAR(pv_iff, $36, 1)
PW_VAR(pv_mode, $37, 1)
PW_VAR(pv_cut, $38, 1)
PW_VAR(pv_left, $39, 2)
PW_VAR(pv_blk, $3B, 2)
PW_VAR(pv_status, $3D, 1)
PW_VAR(pv_cnt, $3E, 1)
PW_VAR(pv_t1, $3F, 2)
PW_VAR(pv_t2, $41, 2)
PW_VAR(pv_acc, $43, 3)
PW_VAR(pv_step, $46, 2)
PW_VAR(pv_begin, $48, 2)
PW_VAR(pv_by, $4A, 2)
PW_VAR(pv_ls, $4C, 2)
PW_VAR(pv_nc, $4E, 1)
PW_VAR(pv_nh, $4F, 1)
PW_VAR(pv_lim, $50, 2)
PW_VAR(pf_cur, $52, 1)
PW_VAR(pf_depth, $53, 1)
PW_VAR(pf_idx, $54, 1)
PW_VAR(pf_c, $55, 1)
PW_VAR(pf_n, $56, 1)
PW_VAR(pf_g, $57, 1)
PW_VAR(pf_ls, $58, 2)
PW_VAR(pf_place, $5A, 3)
PW_VAR(pf_cp, $5D, 3)
PW_VAR(pf_cs, $60, 3)
PW_VAR(pf_ce, $63, 3)
PW_VAR(pf_parent, $66, 3)
PW_VAR(pv_fl, $69, 1)
PW_VAR(pv_fend, $6A, 2)

; What a goal build keeps from one slice to the next: a mark and the sum of the bytes after it, the
; goal's number, the scratch's base, the top entry, the free end of the entries, the lowest frame, and
; the step and end of the run in hand with the entry below it, and fm's generation byte, pg_gen, as the start read it.
PW_VAR(pg_mark, $6C, 1)
PW_VAR(pg_sum, $6D, 1)
PW_VAR(pg_g, $6E, 1)
PW_VAR(pg_base, $6F, 2)
PW_VAR(pg_top, $71, 2)
PW_VAR(pg_hp, $73, 2)
PW_VAR(pg_fp, $75, 2)
PW_VAR(pg_pp, $77, 2)
PW_VAR(pg_end, $79, 2)
PW_VAR(pg_rb, $7B, 2)
PW_VAR(pg_gen, $7D, 1)
PW_USED             .equ $7E
PG_KEPT_SIZE        .equ PW_USED - (pg_g - PW_VARS)

; The bytes of one call that a goal build uses, in the place of the walk's and pw_find's.
pt_j                .equ PW_VARS + $3E
pt_nh               .equ PW_VARS + $40
pt_nf               .equ PW_VARS + $41
pt_cl               .equ PW_VARS + $42
pt_cp               .equ PW_VARS + $43
pt_rpg              .equ PW_VARS + $45
pt_tpg              .equ PW_VARS + $46
pt_tp               .equ PW_VARS + $47
pt_tl               .equ PW_VARS + $49
pt_skip             .equ PW_VARS + $4B
pt_want             .equ PW_VARS + $4C
pt_tc               .equ PW_VARS + $4D
pt_kind             .equ PW_VARS + $4E
pt_final            .equ PW_VARS + $4F
pt_l1               .equ PW_VARS + $52
pt_tt               .equ PW_VARS + $54
pt_e0               .equ PW_VARS + $56
pt_nodes            .equ PW_VARS + $58
pt_s                .equ PW_VARS + $5C
pt_prev             .equ PW_VARS + $5E
pt_trn              .equ PW_VARS + $60
pt_tro              .equ PW_VARS + $62
pt_trees            .equ PW_VARS + $65
pt_nc               .equ PW_VARS + $66
pr_idx              .equ PW_VARS + $67
pr_cnt              .equ PW_VARS + $68
pt_ntok             .equ PW_VARS + $5A
pt_arg              .equ pt_tp

; What a find writes in the caller's block.
PW_FIND_PLACES      .equ 16 + PW_MAX_SUBGOALS
PW_FIND_SIZE        .equ PW_FIND_PLACES + 3 * PW_MAX_SUBGOALS

; The budget an idle hook passes: its worst slice is within a tenth of 100,000 T-states.
PW_IDLE_BUDGET      .equ 24

; The entry goes in a stack entry's byte for a syntax statement.
PW_SYNTAX           .equ $FF
PW_MARK_RUN         .equ $5A
PW_MARK_DONE        .equ $A5

PW_ERR_UNDERFLOW    .equ 32
PW_ERR_BAD_REF      .equ 33
PW_ERR_FORWARD      .equ 34
PW_ERR_SAVE_EMPTY   .equ 35
PW_ERR_NO_ENTRY     .equ 36
PW_ERR_MANY_ENTRIES .equ 37
PW_ERR_GOALS        .equ 38
PW_ERR_STACK        .equ 39
PW_ERR_SAVED        .equ 40
PW_ERR_CUT          .equ 41
PW_ERR_SYNTAX       .equ 42
PW_ERR_TOTAL        .equ 43
PW_ERR_REFS         .equ 44
PW_ST_MORE             .equ 45
PW_ERR_NO_WALK      .equ 46
PW_ERR_PLACE        .equ 47
PW_ERR_NO_TABLE     .equ 48
PW_ERR_LINKS        .equ 49
PW_ERR_SUBGOALS     .equ 50
PW_ERR_HYPS         .equ 51

; The goal builds' statuses: a goal too large to draw and a tree that does not fit the tree store
; are not errors, the others are.
PW_ST_BIG           .equ 52
PW_ST_FULL          .equ 53
PW_ERR_SCRATCH      .equ 54
PW_ERR_GOAL         .equ 55
PW_ERR_NOTREE       .equ 56
PW_ERR_TREE         .equ 57
PW_ERR_VAR          .equ 58
PW_ERR_EMPTY        .equ 59
PW_ERR_STEP         .equ 60
PW_ERR_SAVEDNO      .equ 61
PW_ERR_SAVEDONE     .equ 62
PW_ERR_GOALARG      .equ 63
PW_ERR_FLOATS       .equ 64

; What fm must hold for a goal build: the kernel's ready word, fm's open mark, a walk fm took over.
PW_NEED_READY       .equ FM_OWNED
PW_NEED_OPEN        .equ FM_OPEN_MAGIC
; What a start writes to the ready word when it did not find fm's mark there: none of 0, the kernel's
; magic, FM_OWNED and FM_WALKED, so that the kernel and fm treat it as any stranger and a failed
; kernel_init, which leaves 0, is not taken for a walk.
PW_MARK_OWN         .equ $5057
#if (PW_MARK_OWN == READY_MAGIC) || (PW_MARK_OWN == 0) || (PW_MARK_OWN == FM_OWNED) || (PW_MARK_OWN == FM_WALKED)
 .error "PW_MARK_OWN must differ from 0, the kernel's ready magic, FM_OWNED and FM_WALKED"
#endif
PW_MODE_GOAL       .equ 3
PW_MODE_GOAL_MORE        .equ 4
PW_GOAL_BLOCK       .equ 255
PW_GOAL_SEAL             .equ $B7
PG_SCRATCH_END      .equ FM_TOKENS + FM_TOKENS_SIZE + $100
PG_TREES_END        .equ FM_TREES + FM_TREES_SIZE
PW_GOAL_BUDGET      .equ 1

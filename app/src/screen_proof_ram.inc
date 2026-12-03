; The proof screen's variables that outlive an enter: the id of the provable typecode, which the walk's
; first call needs and the idle routine looks up once. They live in SCR_VARS after the check job's
; (check_ram.inc, included first), so they survive a key wait and an auto power down. PVW_TCCRC is
; the library's CRC-32 as the header holds it when PVW_TC was found, and PVW_TCOK is 1 once PVW_TC holds
; the id of `|-` among the constants, or FFh when the library has none.
PVW_STATIC_BASE	.equ (SCR_VARS + SCR_USED + CK_USED)
PVW_STATIC_SIZE	.equ (SCR_VARS_SIZE - SCR_USED - CK_USED - SESSION_VARS_SIZE)
#define PVWSTATIC_NEXT 0
#macro PVW_STATIC(name, offset, size)
RAM_VAR(name, PVW_STATIC_BASE, offset, size, PVW_STATIC_SIZE, PVWSTATIC_NEXT, "the proof screen's static variables overlap, leave a gap, or run past SCR_VARS_SIZE in ram_map.inc")
#define PVWSTATIC_NEXT eval(offset + size)
#endmacro

PVW_STATIC(PVW_TCCRC, $00, 4)
PVW_STATIC(PVW_TCOK, $04, 1)
PVW_STATIC(PVW_TC, $05, 1)

; The sizes the busy account estimates by, from the statements the build and the node tables have seen of the
; open under way: the tokens of all of them and the goal's tokens
; (a subgoal's are in PVW_SUBS, over its number once it is built).
PVW_STATIC(PVW_TOK, $06, 2)
PVW_STATIC(PVW_GTOK, $08, 1)

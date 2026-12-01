; The proof screen's variables that outlive an enter: the id of the provable typecode, which the walk's
; first call needs and the idle routine looks up once. They live in SCR_VARS after the check job's
; (check_ram.inc, included first), so they survive a key wait and an auto power down. PS_TCCRC is
; the library's CRC-32 as the header holds it when PS_TC was found, and PS_TCOK is 1 once PS_TC holds
; the id of `|-` among the constants, or FFh when the library has none.
PS_STATIC_BASE	.equ SCR_VARS + SCR_USED + CK_USED
PS_STATIC_SIZE	.equ SCR_VARS_SIZE - SCR_USED - CK_USED
#define PSTATIC_NEXT 0
#macro PS_STATIC(name, offset, size)
RAM_VAR(name, PS_STATIC_BASE, offset, size, PS_STATIC_SIZE, PSTATIC_NEXT, "the proof screen's static variables overlap, leave a gap, or run past SCR_VARS_SIZE in ram_map.inc")
#define PSTATIC_NEXT eval(offset + size)
#endmacro

PS_STATIC(PS_TCCRC, $00, 4)
PS_STATIC(PS_TCOK, $04, 1)
PS_STATIC(PS_TC, $05, 1)

; The sizes the busy account estimates by, from the statements the build and the node tables have seen of the
; open under way: the tokens of all of them and the goal's tokens
; (a subgoal's are in PS_SUBS, over its number once it is built).
PS_STATIC(PS_TOK, $06, 2)
PS_STATIC(PS_GTOK, $08, 1)

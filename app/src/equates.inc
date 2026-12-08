#include "ram_map.inc"

#define bcall(addr) rst 28h \ .dw addr
#define bjump(addr) call 50h \ .dw addr

_GetCSC          = 4018h
_ChkFindSym      = 42F1h
_EnoughMem       = 42FDh
_MemChk          = 42E5h
_CreateAppVar    = 4E6Ah
_InsertMem       = 42F7h
_DelMem          = 4357h
_CreateRList     = 4315h
_DelVarArc       = 4FC6h
_Arc_Unarc       = 4FD8h
_LoadDEIndPaged  = 501Ah
_FlashToRam      = 5017h
_JForceCmdNoChar = 4027h
_JForceCmd      = 402Ah
_AppInit         = 404Bh
_PutC            = 4504h
_ClrLCDFull      = 4540h
_GrBufCpy        = 486Ah
_GetKey          = 4972h
kbdScanCode      = 843Fh
curRow           = 844Bh
curCol           = 844Ch
_NewLine         = 452Eh
OP1              = 8478h
OP2              = 8483h
OP3              = 848Eh
OP4              = 8499h
OP5              = 84A4h
appVarObj        = 15h
symTable         = 0FE66h
progPtr          = 9830h
pTemp            = 982Eh
plotSScreen      = 9340h
appBackUpScreen  = 9872h
#if (plotSScreen < UI_FRAME) || (plotSScreen > UI_FRAME)
 .error "UI_FRAME in ram_map.inc must be plotSScreen"
#endif
#if (appBackUpScreen < KD_SCRATCH) || (appBackUpScreen > KD_SCRATCH)
 .error "KD_SCRATCH in ram_map.inc must be appBackUpScreen"
#endif
smallEditRAM     = 90D3h
XFact            = 913Fh
cmdShadow        = 966Eh
cmdShadCur       = 96EEh
editTop          = 96F4h
editCursor       = 96F6h
#if (smallEditRAM < SCR_VARS) || (smallEditRAM > SCR_VARS)
 .error "SCR_VARS in ram_map.inc must be smallEditRAM"
#endif
#if (XFact < (SCR_VARS + SCR_VARS_SIZE)) || (XFact > (SCR_VARS + SCR_VARS_SIZE))
 .error "SCR_VARS in ram_map.inc must end where XFact starts"
#endif
#if (cmdShadow < SCR_STACK) || (cmdShadow > SCR_STACK)
 .error "SCR_STACK in ram_map.inc must be cmdShadow"
#endif
#if (cmdShadCur < (SCR_STACK + SCR_STACK_SIZE)) || (cmdShadCur > (SCR_STACK + SCR_STACK_SIZE))
 .error "SCR_STACK in ram_map.inc must end where cmdShadCur starts"
#endif
#if (cmdShadCur < HOME_STATE) || (cmdShadCur > HOME_STATE)
 .error "HOME_STATE in ram_map.inc must start at cmdShadCur"
#endif
#if (editTop < HOME_PENDING) || (editTop > HOME_PENDING)
 .error "HOME_PENDING in ram_map.inc must start at editTop"
#endif
#if ((editCursor + 2) < (HOME_PENDING + HOME_PENDING_LEN)) || ((editCursor + 2) > (HOME_PENDING + HOME_PENDING_LEN))
 .error "HOME_PENDING_LEN in ram_map.inc must cover editTop and editCursor, 4 bytes"
#endif
#if ((cmdShadCur + 2) < (HOME_STATE + HOME_STATE_SIZE)) || ((cmdShadCur + 2) > (HOME_STATE + HOME_STATE_SIZE))
 .error "HOME_STATE in ram_map.inc must be the two bytes of cmdShadCur"
#endif
libPage          = KD_SCRATCH
appStatus        = KD_SCRATCH + 1
#if (libPage >= (KD_SCRATCH + KD_SCRATCH_SIZE)) || (appStatus >= (KD_SCRATCH + KD_SCRATCH_SIZE))
 .error "libPage and appStatus must lie inside KD_SCRATCH in ram_map.inc"
#endif
skClear          = 0Fh
kClear           = 09h
onFlags          = 9
APIFlg           = 28h
appRunning       = 4
appLaunched      = 6
onInterrupt      = 4
graphFlags       = 3
graphDraw        = 0
scriptFlags      = 33h
_GetBaseVer      = 4C6Fh
appData          = 8000h
APP_DATA_SIZE    = 256
textShadow       = 8508h
TEXT_SHADOW_SIZE = 128
saveSScreen      = 86ECh
SAVE_SCREEN_SIZE = 768
statVars         = 8A3Ah
STAT_VARS_SIZE   = 531
prevData         = 9198h
PREV_DATA_SIZE   = 283
#if (APP_SENTINEL < saveSScreen) || (APP_SENTINEL >= (saveSScreen + SAVE_SCREEN_SIZE))
 .error "APP_SENTINEL in ram_map.inc must lie inside saveSScreen"
#endif
APP_SENTINEL_FRAME = UI_FRAME + (APP_SENTINEL - saveSScreen)

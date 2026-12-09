; The OS calls of the session's two AppVars (try_session.inc), one thin routine each, since no
; routine off the entry page makes an OS call. The Try page reaches them through FAR_JUMP_ENTRY
; stubs, which keep A, BC, DE, HL and IY, so each routine sees the registers its OS call takes
; and leaves what the call returns. OP1 holds the variable's name where the call reads it. The
; session's variables are made, found and deleted here and nowhere else.
;
;   ts_os_find     _ChkFindSym: carry set when OP1 is absent; else DE = the size word, B = the page
;   ts_os_enough   _EnoughMem: HL = bytes; carry set when they are not free
;   ts_os_create   _CreateAppVar: HL = the size; DE = the size word
;   ts_os_delete   _DelVarArc, after ts_os_find found it, with its DE, HL and B
;   ts_os_insert   _InsertMem: HL = bytes, DE = the address they open at
;   ts_os_cut      _DelMem: HL = the address, DE = bytes
;   ts_os_flash    _FlashToRam: A = the page, HL = the flash address, DE = the RAM address, BC = bytes
ts_os_find:
	bcall(_ChkFindSym)
	ret
ts_os_enough:
	bcall(_EnoughMem)
	ret
ts_os_create:
	bcall(_CreateAppVar)
	ret
ts_os_delete:
	bcall(_DelVarArc)
	ret
ts_os_insert:
	bcall(_InsertMem)
	ret
ts_os_cut:
	bcall(_DelMem)
	ret
ts_os_flash:
	bcall(_FlashToRam)
	ret

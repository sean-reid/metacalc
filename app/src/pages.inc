; The app's five code pages and the far entries between them. The pages are assembled in this
; order, each at 4000h, and the library follows the last:
;   0  entry   header, shell, screens, the shell's constant strings (strings.inc), the stage
;              table and the status table store with a library, app_key and every OS call; the
;              far entries of the other four
;   1  draw    the canvas (ui/) and fm (fm/); the far entries of the reader
;   2  data    the reader (lib/) and the walk (pw/)
;   3  kernel  the proof kernel (kernel/), the editor's engine (eg/) with its wrappers for the Try screen
;              (eg_wrappers.inc) and, in a build with CHECK_JOB, the check job (check.inc)
;   4  try     the session's variables (try_session.inc), the walk of the symbol table (try_walk.inc), the list of saved proofs (try_list.inc), the delete of one (try_delete.inc) and the Try screen (screen_try.inc) with its stubs
;              into the engine (far_eg.inc)
; A routine on one page calls a routine on another through its far entry, a stub on the caller's
; page that loads IX and jumps to farcall.inc's far_pageN for the callee's page N. FAR_JUMP_ENTRY,
; FAR_JUMP_DRAW, FAR_JUMP_DATA, FAR_JUMP_KERNEL and FAR_JUMP_TRY are the only places a page number
; is written next to a routine, and APP_PAGE refuses a page that is not assembled in its turn. The
; canvas, the reader and the kernel call nothing off their page. The check job, on the kernel's page, calls the store
; and the reader through the stubs of far_job.inc and the entry page calls it through those of
; far_check.inc. No routine off the entry page makes an OS call: the session's variables
; (try_session.inc) reach the OS through one thin routine each on the entry page (try_os.inc), and
; page 4's stubs to them are FAR_JUMP_ENTRY. The entry page reaches the session and the Try screen through the stubs of
; far_try.inc and screens.inc, which are FAR_JUMP_TRY.
;
; A far call destroys IX, which the reader's own contract keeps: a caller across pages holds
; nothing in IX over the call. The engine takes IX = the workspace at every entry, so the Try screen calls an entry
; through a stub of page 4 (far_eg.inc) to a wrapper on page 3 (eg_wrappers.inc) that loads IX from TY_BASE.
;
; Pointers: a string or table handed to a routine on another page is in RAM or on that page, since
; the callee runs with its own page mapped. The shell's strings are on the entry page, which the
; canvas cannot read: a screen's draw copies the strings it needs into APP_STAGE (text.inc,
; strings.inc) and passes the copy's addresses, so a new screen adds nothing to the draw page. The
; kernel_init parameter block is in RAM.
;
; APP_PAGE_END(n) stops the assembly when page n runs past 4000h to 7FFFh, which spasm does not do
; by itself, and prints the bytes the page uses. APP_PAGE_FILL(n) does the same and then pads the
; page to its end. APP_PAGE_LAST(n) is APP_PAGE_END for the last page when no library follows it.

#define APP_CODE_PAGES 5
PAGE_ENTRY      = 0
PAGE_DRAW       = 1
PAGE_DATA       = 2
PAGE_KERNEL     = 3
PAGE_TRY        = 4

; The stub's body, written once for each page: every stub, on whichever page it sits, comes from
; these five macros, and farcall.inc's far_pageN is named nowhere else.
#macro FAR_JUMP_ENTRY(real)
	ld ix, real
	jp far_page0
#endmacro

#macro FAR_JUMP_DRAW(real)
	ld ix, real
	jp far_page1
#endmacro

#macro FAR_JUMP_DATA(real)
	ld ix, real
	jp far_page2
#endmacro

#macro FAR_JUMP_KERNEL(real)
	ld ix, real
	jp far_page3
#endmacro

#macro FAR_JUMP_TRY(real)
	ld ix, real
	jp far_page4
#endmacro

#macro FAR_LABEL_TO_ENTRY(real, stub)
stub .equ $
	FAR_JUMP_ENTRY(real)
#endmacro

#macro FAR_LABEL_TO_DRAW(real, stub)
stub .equ $
	FAR_JUMP_DRAW(real)
#endmacro

#macro FAR_LABEL_TO_DATA(real, stub)
stub .equ $
	FAR_JUMP_DATA(real)
#endmacro

#macro FAR_LABEL_TO_KERNEL(real, stub)
stub .equ $
	FAR_JUMP_KERNEL(real)
#endmacro

#macro FAR_LABEL_TO_TRY(real, stub)
stub .equ $
	FAR_JUMP_TRY(real)
#endmacro

; A list line is FAR_ENTRY_ENTRY(routine, stub), FAR_DRAW_ENTRY(routine, stub),
; FAR_DATA_ENTRY(routine, stub), FAR_KERNEL_ENTRY(routine, stub) or FAR_TRY_ENTRY(routine, stub).
; A stub is a label and its code the first time a list is included.
; A page that repeats a list defines FAR_DATA_ENTRY as FAR_JUMP_DATA, which writes the same code
; without a label, at the same address as the first page, so one label serves every page that has
; the stub.
#define FAR_ENTRY_ENTRY(real, stub) FAR_LABEL_TO_ENTRY(real, stub)
#define FAR_DRAW_ENTRY(real, stub) FAR_LABEL_TO_DRAW(real, stub)
#define FAR_DATA_ENTRY(real, stub) FAR_LABEL_TO_DATA(real, stub)
#define FAR_KERNEL_ENTRY(real, stub) FAR_LABEL_TO_KERNEL(real, stub)
#define FAR_TRY_ENTRY(real, stub) FAR_LABEL_TO_TRY(real, stub)

; farcall.inc pads a page up to FAR_CALL: every page after the entry page starts with no header
; and needs it, and on the entry page, where the header and jump already reach FAR_CALL, it is no
; bytes.
#define FAR_PAD

#define PAGE_NEXT 1

#macro APP_PAGE(n)
#if n != PAGE_NEXT
 .error "the code pages are not assembled in order"
#endif
#define PAGE_NEXT eval(n + 1)
.org 4000h
#endmacro

#macro APP_PAGE_END(n)
#if $ > 8000h
 .error "a code page is over 16384 bytes"
#endif
.echo "code page ", n, ": ", $ - 4000h, " of 16384 bytes\n"
#endmacro

; The last page, with no library after it, is followed by the 96 byte signature in the same page.
#macro APP_PAGE_LAST(n)
#if $ > (8000h - 96)
 .error "the last code page leaves no room for the signature"
#endif
APP_PAGE_END(n)
#endmacro

#macro APP_PAGE_FILL(n)
APP_PAGE_END(n)
.fill 8000h - $, 0
#endmacro

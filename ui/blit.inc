; ui_blit   copies the text rows of the frame whose bits are set in ui_dirty to the LCD through ports
;           10h and 11h, one column of bytes at a time in 8 bit mode with the row counter incrementing,
;           then stores that mask in ui_sent and 0 in ui_dirty; a row not in it is not sent and the LCD
;           keeps what it has. Before each write it waits for the busy flag, bit 7 of port 10h, to clear,
;           so it holds at 6 and 15 MHz. Each wait gives up after UI_BUSY_LIMIT polls, 8,925 T-states
;           against a busy window of 50 clocks in the emulator, and writes anyway, so a flag stuck busy
;           costs pixels, not a hang, but a blit of the full mask then takes about 7.1 million T-states,
;           1.2 s at 6 MHz. The controller is left in 8 bit mode with increment mode 5. Interrupts are
;           off for the whole call and come back as the caller had them, on every exit: a handler that
;           wrote the LCD mid-column would put the rest of the column elsewhere, and one running inside
;           the blit would push into the list; a handler must not call the canvas, since the call
;           overwrites the scratch bytes. ui_dirty and ui_sent hold nothing across an auto power down.
;           The mask is read once and decides one of three ways.
;           $FF: the whole frame, a command 20h + column and the row command 80h then 64 bytes in each
;           of the 12 columns, in a fixed sequence of instructions between the accesses to the ports,
;           the sequence the LCD timing was accepted with, so every gap is the same at 6 and 15 MHz.
;           Its variables are ui_cnt and ui_blk, and nothing is built.
;           0: the two mode commands with the same instructions between them, and nothing else.
;           Any other mask: the list of the mask's runs is built before the first port access, at most
;           four runs, in the scratch bytes at UI_VARS offsets 00h to 0Fh (the text and soft key
;           scratch, which hold nothing between calls); four bytes a run: the row command, the block
;           count plus 1, and the 16 bit step to add to the frame pointer after the run, 96 a skipped
;           row, or for the last run back to the first run's start in the next byte column, which is
;           the only step that sets carry. It also uses ui_kb+1 and ui_kn (10h, 11h), ui_blk, ui_sp and
;           ui_iff. Per column it sends the command 20h + column, then for each run the row command
;           80h + 8r and the eight bytes of each of its rows. SP points into the list while the
;           columns are sent and is restored from ui_sp on every exit, so the stack needed is the
;           return address only: 2 bytes. The data bytes keep the gaps they have in a full frame, inside
;           a block and at a block's head; the byte after a row command is reached through the block
;           head's count update (a load, a decrement and a store of ui_blk) and its ld de,UI_STRIDE, 40
;           T-states and 4 fetches before its load, where the full frame has 20 T-states after its
;           row command. Every command has at least the gap the full frame gives it before the next
;           access. The last poll to a row command's write is one 4 T-state load, a full frame's is 7.
;           A full frame has no row command whose operand is not 80h and none after data in a column;
;           the partial path has both, and each is at least 115 T-states and 12 fetches after the last
;           data write, the full frame's column end, and 40 T-states and 4 fetches before its first
;           byte. The last data write of a column to the next column command is 128 T-states and 13
;           fetches.
;           destroys AF BC DE HL

#if ((UI_VARS + 16) > (ui_kb + 1)) || ((ui_kb + 3) > ui_dirty) || ((ui_kn + 1) > ui_dirty)
 .error "the blit's list and its scratch must lie in UI_VARS below ui_dirty"
#endif

#macro WAIT
	ld b,UI_BUSY_LIMIT
	in f,(c)
	jp p,$+5
	djnz $-5
#endmacro

; two NOPs put the first poll just after the controller's busy window ends
#macro BYTE
	ld a,(hl)
	add hl,de
	nop
	nop
	WAIT
	out (LCD_DATA),a
#endmacro

ui_blit:
	ld a,i
	jp pe,bl_on
	ld a,i
	jp pe,bl_on
	xor a
	jr bl_go
bl_on:
	ld a,1
bl_go:
	ld (ui_iff),a
bl_mask:
	di
	ld (ui_sp),sp
	ld hl,ui_dirty
	ld a,(hl)
	ld (hl),0
	ld (ui_sent),a
	or a
	jp z,bl_modes
	inc a
	jp z,bl_full
	dec a
	jp ui_blit_list
bl_modes:
	ld c,LCD_CMD
	WAIT
	ld a,$01
	out (LCD_CMD),a
	WAIT
	ld a,$05
	out (LCD_CMD),a
	ld a,(ui_sent)
	or a
	jp z,bl_done
	ld a,$20
	ld (ui_kn),a
bl_sp:
	ld sp,UI_VARS
bl_col:
	WAIT
	ld a,(ui_kn)
	out (LCD_CMD),a
bl_run:
	ld c,LCD_CMD
	nop
	nop
	nop
	pop de
	ld a,d
	ld (ui_blk),a
	WAIT
	ld a,e
	out (LCD_CMD),a
	ld a,(ui_blk)
	dec a
	ld (ui_blk),a
	ld de,UI_STRIDE
bl_send:
	BYTE
	BYTE
	BYTE
	BYTE
	BYTE
	BYTE
	BYTE
	BYTE
	ld a,(ui_blk)
	dec a
	ld (ui_blk),a
	jp nz,bl_send
	pop de
	add hl,de
	jp nc,bl_run
	ld a,(ui_kn)
	inc a
	ld (ui_kn),a
	cp $20+UI_STRIDE
	jp nz,bl_sp
bl_done:
	ld sp,(ui_sp)
	ld a,(ui_iff)
	or a
	ret z
	ei
	ret
bl_full:
	ld c,LCD_CMD
	WAIT
	ld a,$01
	out (LCD_CMD),a
	WAIT
	ld a,$05
	out (LCD_CMD),a
	ld hl,UI_FRAME
	ld de,UI_STRIDE
	ld a,$20
	ld (ui_cnt),a
bf_col:
	WAIT
	ld a,(ui_cnt)
	out (LCD_CMD),a
	WAIT
	ld a,$80
	out (LCD_CMD),a
	ld a,UI_HEIGHT/8
	ld (ui_blk),a
bf_block:
	BYTE
	BYTE
	BYTE
	BYTE
	BYTE
	BYTE
	BYTE
	BYTE
	ld a,(ui_blk)
	dec a
	ld (ui_blk),a
	jp nz,bf_block
	ld bc,1-UI_FRAME_SIZE
	add hl,bc
	ld c,LCD_CMD
	ld a,(ui_cnt)
	inc a
	ld (ui_cnt),a
	cp $20+UI_STRIDE
	jp nz,bf_col
	jp bl_done
ui_blit_end:

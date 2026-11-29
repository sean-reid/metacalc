; The speed write and the key wait lcdcheck and blitcheck share. The including file defines S_WAITS,
; the label leave, which ends the app, and onbreak.inc's routines.

; Contract: interrupts off. A is 0 for 6 MHz or 1 for 15. Writes port 20h. Destroys nothing else.
set_speed:
	out (20h),a
	ret

; Returns the key _GetKey gave in A, or leaves for CLEAR. An ON press is not a key: it is let go and cleared, and the wait goes on.
wait_key:
	ld hl,S_WAITS
	inc (hl)
key_again:
	ei
	bcall(_GetKey)
	bit onInterrupt,(iy + onFlags)
	jr nz,key_on
	cp kClear
	jp z,leave
	ret
key_on:
	call on_release_and_clear
	jr key_again

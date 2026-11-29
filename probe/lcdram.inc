; The size of the OS's appBackUpScreen, which the probes read the LCD back into. The equates name
; its address only; 768 bytes, one 96 by 64 screen, is the size the TI-83 Plus SDK documents for it.
APP_BACKUP_SIZE = 768

#if (UI_FRAME_SIZE > APP_BACKUP_SIZE)
 .error "a frame does not fit in appBackUpScreen"
#endif

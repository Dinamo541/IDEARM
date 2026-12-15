; SHARED.ASM - the module both programs of the folder link.
; finish: ends the program with the exit code in AL.
.MODEL small
.CODE
PUBLIC finish
finish PROC
        mov     ah, 4Ch
        int     21h
finish ENDP
END

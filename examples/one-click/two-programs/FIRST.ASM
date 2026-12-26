; FIRST.ASM - one of two programs that share a module (sample for one-click Run).
; It ends with exit code 1; SECOND.ASM, beside it, ends with 2.
.MODEL small
.STACK 100h
INCLUDE CODES.INC
EXTRN finish:NEAR

.DATA
banner  DB 'First program of the folder.', 13, 10, '$'

.CODE
first PROC
        mov     ax, @DATA
        mov     ds, ax
        mov     dx, OFFSET banner
        mov     ah, 09h
        int     21h
        mov     al, FIRST_CODE
        call    finish
first ENDP
END first

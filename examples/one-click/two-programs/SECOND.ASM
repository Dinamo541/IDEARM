; SECOND.ASM - the other program of the folder (sample for one-click Run).
; It ends with exit code 2; FIRST.ASM, beside it, ends with 1.
.MODEL small
.STACK 100h
INCLUDE CODES.INC
EXTRN finish:NEAR

.DATA
banner  DB 'Second program of the folder.', 13, 10, '$'

.CODE
second PROC
        mov     ax, @DATA
        mov     ds, ax
        mov     dx, OFFSET banner
        mov     ah, 09h
        int     21h
        mov     al, SECOND_CODE
        call    finish
second ENDP
END second

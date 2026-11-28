; HELLO.ASM - a TASM program alone in its folder (sample for one-click Run).
; LOCALS exists only in TASM, so IDEARM recognizes the assembler by itself.
LOCALS
.MODEL small
.STACK 100h

.DATA
greeting DB 'Hello from TASM, without a project.', 13, 10, '$'

.CODE
start:
        mov     ax, @data
        mov     ds, ax
        mov     dx, OFFSET greeting
        mov     ah, 09h
        int     21h
        jmp     @@done
@@done:
        mov     ax, 4C00h
        int     21h
END start

; HELLO.ASM - a TASM program alone in its folder (sample for one-click Run).
; Ideal mode is TASM's own syntax, so IDEARM recognizes the assembler by itself.
IDEAL
MODEL small
STACK 100h

DATASEG
greeting DB 'Hello from TASM, without a project.', 13, 10, '$'

CODESEG
start:
        mov     ax, @data
        mov     ds, ax
        mov     dx, OFFSET greeting
        mov     ah, 09h
        int     21h
        mov     ax, 4C00h
        int     21h
END start

; HELLOM.ASM - a MASM program (sample for one-click Run).
; PROTO and INVOKE exist only in MASM, so IDEARM recognizes the assembler by itself.
.MODEL small
.STACK 100h

show PROTO NEAR C, text:WORD

.DATA
greeting DB 'Hello from MASM, without a project.', 13, 10, '$'

.CODE
show PROC NEAR C, text:WORD
        mov     dx, text
        mov     ah, 09h
        int     21h
        ret
show ENDP

main PROC
        mov     ax, @data
        mov     ds, ax
        INVOKE  show, OFFSET greeting
        mov     ax, 4C00h
        int     21h
main ENDP
END main

; hello64.asm - a 64-bit Windows console program for NASM (sample for one-click Run).
; The 64-bit registers and the Windows functions it imports tell IDEARM what it is.
default rel

global main
extern GetStdHandle
extern WriteFile
extern ExitProcess

section .data
    greeting     db "Hello from NASM, 64 bits, without a project.", 13, 10
    greeting_len equ $ - greeting

section .bss
    written      resd 1

section .text
main:
    sub     rsp, 40                 ; 32 bytes of shadow space, plus 8 to align the stack
    mov     ecx, -11                ; STD_OUTPUT_HANDLE
    call    GetStdHandle
    mov     rcx, rax                ; where to write
    lea     rdx, [greeting]         ; what to write
    mov     r8d, greeting_len       ; how many bytes
    lea     r9, [written]           ; receives how many were written
    mov     qword [rsp + 32], 0     ; no overlapped structure
    call    WriteFile
    xor     ecx, ecx                ; exit code 0
    call    ExitProcess

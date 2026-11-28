; UNSURE.ASM - a NASM program that does not say what it is for (sample for one-click Run).
; Nothing here tells 32 bits from 64, so IDEARM asks once and remembers the answer.
; It ends with exit code 0 either way: 32-bit Windows starts at _main and 64-bit at main.
global main
global _main

section .text
main:
_main:
    xor     eax, eax
    ret

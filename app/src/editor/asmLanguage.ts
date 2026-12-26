// The `asm` language: one Monarch grammar for the TASM, MASM and NASM dialects.
// It only colours; everything semantic comes from the backend. The word lists hold every word of the
// backend's catalog, which `asmLanguage.test.ts` checks: no dialect loses a colour the Java editor gave it.
import type { languages } from "monaco-editor/editor/editor.api";

export const ASM_LANGUAGE_ID = "asm";

/** File extensions the editor opens as Assembly. */
export const ASM_EXTENSIONS = [".asm", ".inc", ".mac", ".s"];

export const isAssemblyPath = (path: string) => {
  const lower = path.toLowerCase();
  return ASM_EXTENSIONS.some((extension) => lower.endsWith(extension));
};

export const INSTRUCTIONS = [
  // Data transfer
  "mov", "movsx", "movzx", "movsxd", "xchg", "lea", "lds", "les", "lfs", "lgs", "lss", "push", "pop", "pusha",
  "popa", "pushad", "popad", "pushf", "popf", "pushfd", "popfd", "pushfq", "popfq", "xlat", "xlatb", "lahf", "sahf",
  "cbw", "cwd", "cwde", "cdq", "cdqe", "cqo", "bswap", "cmpxchg", "xadd",
  // Arithmetic
  "add", "adc", "sub", "sbb", "inc", "dec", "neg", "cmp", "mul", "imul", "div", "idiv", "aaa", "aas", "aam", "aad",
  "daa", "das",
  // Logic, shifts and bits
  "and", "or", "xor", "not", "test", "shl", "sal", "shr", "sar", "rol", "ror", "rcl", "rcr", "shld", "shrd", "bt",
  "bts", "btr", "btc", "bsf", "bsr",
  // Control flow
  "jmp", "call", "ret", "retn", "retf", "iret", "iretd", "iretq", "int", "into", "int3", "loop", "loope", "loopz",
  "loopne", "loopnz", "jcxz", "jecxz", "jrcxz", "enter", "leave", "syscall", "sysenter",
  "ja", "jae", "jb", "jbe", "jc", "je", "jg", "jge", "jl", "jle", "jna", "jnae", "jnb", "jnbe", "jnc", "jne", "jng",
  "jnge", "jnl", "jnle", "jno", "jnp", "jns", "jnz", "jo", "jp", "jpe", "jpo", "js", "jz",
  "seta", "setae", "setb", "setbe", "setc", "sete", "setg", "setge", "setl", "setle", "setna", "setnae", "setnb",
  "setnbe", "setnc", "setne", "setng", "setnge", "setnl", "setnle", "setno", "setnp", "setns", "setnz", "seto",
  "setp", "setpe", "setpo", "sets", "setz",
  "cmova", "cmovae", "cmovb", "cmovbe", "cmovc", "cmove", "cmovg", "cmovge", "cmovl", "cmovle", "cmovne", "cmovnz",
  "cmovz", "cmovs", "cmovns",
  // Strings
  "movs", "movsb", "movsw", "movsd", "movsq", "cmps", "cmpsb", "cmpsw", "cmpsd", "cmpsq", "scas", "scasb", "scasw",
  "scasd", "scasq", "lods", "lodsb", "lodsw", "lodsd", "lodsq", "stos", "stosb", "stosw", "stosd", "stosq", "rep",
  "repe", "repz", "repne", "repnz", "ins", "insb", "insw", "outs", "outsb", "outsw",
  // Flags, processor control and I/O
  "clc", "stc", "cmc", "cld", "std", "cli", "sti", "hlt", "nop", "wait", "lock", "esc", "in", "out", "cpuid",
  "rdtsc",
  // x87
  "fld", "fst", "fstp", "fild", "fist", "fistp", "fadd", "faddp", "fsub", "fsubp", "fmul", "fmulp", "fdiv", "fdivp",
  "fcom", "fcomp", "fcompp", "fchs", "fabs", "fsqrt", "finit", "fninit", "fwait", "fxch", "fldz", "fld1", "fldpi",
  // The rest of the catalog of the Academic Center: system, MMX, SSE and AVX
  "movabs", "cmovnbe", "cmovnb", "cmovnae", "cmovna", "cmovnc", "cmovnle", "cmovnl", "cmovnge", "cmovng", "cmovo",
  "cmovno", "cmovp", "cmovpe", "cmovnp", "cmovpo", "insd", "outsd", "ud2", "ftst", "fstsw", "fnstsw", "bound",
  "arpl", "lar", "lsl", "sysret", "salc", "icebp", "int1", "lgdt", "lidt", "lmsw", "smsw", "sldt", "str", "verr",
  "verw", "clts", "invlpg", "rdmsr", "wrmsr", "rsm", "sysexit", "swapgs", "rdtscp", "lldt", "ltr", "sgdt", "sidt",
  "invd", "wbinvd", "emms", "movd", "movq", "paddb", "paddw", "paddd", "pxor", "pcmpeqb", "movss", "addss", "addsd",
  "mulsd", "comisd", "ucomisd", "cvtsi2sd", "cvtsd2si", "movaps", "movups", "movdqa", "movdqu", "addps", "mulps",
  "divps", "sqrtps", "xorps", "andps", "ldmxcsr", "stmxcsr", "fxsave", "fxrstor", "pshufb", "vaddps", "vmovaps",
  "vzeroupper", "vpxor", "subps", "maxps", "minps", "rcpps", "rsqrtps", "movapd", "movupd", "addpd", "subpd",
  "mulpd", "divpd", "paddq", "psubq", "addsubps", "haddps", "dpps", "roundps", "pcmpestri", "crc32", "vmulps",
  "vmovups", "vpaddd",
];

export const REGISTERS = [
  "al", "ah", "bl", "bh", "cl", "ch", "dl", "dh", "ax", "bx", "cx", "dx", "si", "di", "bp", "sp", "ip", "cs", "ds",
  "es", "ss", "fs", "gs", "flags", "eax", "ebx", "ecx", "edx", "esi", "edi", "ebp", "esp", "eip", "eflags", "rax",
  "rbx", "rcx", "rdx", "rsi", "rdi", "rbp", "rsp", "rip", "rflags", "sil", "dil", "bpl", "spl", "r8", "r9", "r10",
  "r11", "r12", "r13", "r14", "r15", "r8d", "r9d", "r10d", "r11d", "r12d", "r13d", "r14d", "r15d", "r8w", "r9w",
  "r10w", "r11w", "r12w", "r13w", "r14w", "r15w", "r8b", "r9b", "r10b", "r11b", "r12b", "r13b", "r14b", "r15b",
  "st", "st0", "st1", "st2", "st3", "st4", "st5", "st6", "st7", "cr0", "cr2", "cr3", "cr4", "dr0", "dr1", "dr2",
  "dr3", "dr6", "dr7", "xmm0", "xmm1", "xmm2", "xmm3", "xmm4", "xmm5", "xmm6", "xmm7", "xmm8", "xmm9", "xmm10",
  "xmm11", "xmm12", "xmm13", "xmm14", "xmm15",
];

/** Directives and operators written as bare words. */
export const DIRECTIVES = [
  // Data definition
  "db", "dw", "dd", "dq", "dt", "df", "dp", "dup", "byte", "sbyte", "word", "sword", "dword", "sdword", "fword",
  "qword", "tbyte", "real4", "real8", "real10", "resb", "resw", "resd", "resq", "rest", "times", "incbin",
  // Symbols and structure (TASM / MASM)
  "equ", "label", "proc", "endp", "segment", "ends", "end", "assume", "group", "org", "public", "extrn", "extern",
  "externdef", "global", "comm", "include", "includelib", "macro", "endm", "local", "struc", "struct", "union",
  "record", "typedef", "proto", "invoke", "uses", "ideal", "masm", "model", "stack", "data", "code", "const",
  "title", "name", "page", "subttl", "comment", "option", "even", "align", "locals", "nolocals", "jumps", "nojumps",
  "smart", "nosmart", "if", "ifdef", "ifndef", "ife", "ifb", "ifnb", "ifidn", "ifdif", "else", "elseif", "endif",
  "rept", "irp", "irpc", "exitm", "purge", "textequ", "catstr", "substr", "instr", "sizestr",
  // Operators and distances
  "ptr", "offset", "seg", "short", "near", "far", "type", "length", "lengthof", "size", "sizeof", "this", "high",
  "low", "addr", "mod", "eq", "ne", "lt", "le", "gt", "ge", "tiny", "small", "medium", "compact", "large", "huge",
  "flat", "stdcall", "pascal", "basic", "fortran", "nothing", "para", "use16", "use32", "use64",
  // NASM
  "section", "bits", "default", "rel", "abs", "absolute", "istruc", "iend", "at", "endstruc", "strict", "nosplit",
  "cpu", "common", "reso", "resy", "resz",
  // TASM processor and compatibility modes
  "p386", "p486", "p586", "quirks",
];

const NUMBER_SEPARATOR = "[0-9a-f_]*";

/**
 * Number literals in the order the tokenizer tries them. The suffix forms come first: `0bh` is hexadecimal,
 * not a binary prefix, and `101b` is binary, not a hexadecimal digit run.
 */
export const NUMBER_PATTERNS = {
  hexSuffix: new RegExp(`[0-9]${NUMBER_SEPARATOR}h\\b`, "i"),
  hexPrefix: /0[xh][0-9a-f_]+\b/i,
  hexDollar: /\$[0-9][0-9a-f_]*\b/i,
  binaryPrefix: /0[by][01_]+\b/i,
  binarySuffix: /[01][01_]*[by]\b/i,
  octal: /(?:0[oq][0-7_]+|[0-7][0-7_]*[oq])\b/i,
  float: /[0-9]+\.[0-9]*(?:e[+-]?[0-9]+)?\b/i,
  decimal: /(?:0[dt])?[0-9][0-9_]*[dt]?\b/i,
};

export const asmLanguageConfiguration: languages.LanguageConfiguration = {
  comments: { lineComment: ";" },
  brackets: [
    ["[", "]"],
    ["(", ")"],
  ],
  autoClosingPairs: [
    { open: "[", close: "]" },
    { open: "(", close: ")" },
    { open: "'", close: "'", notIn: ["string", "comment"] },
    { open: '"', close: '"', notIn: ["string", "comment"] },
  ],
  wordPattern: /[.%]?[A-Za-z_@?$][\w@?$.]*|\d[\da-fA-F_]*[A-Za-z]?/,
};

export const asmLanguage: languages.IMonarchLanguage = {
  defaultToken: "",
  ignoreCase: true,
  instructions: INSTRUCTIONS,
  registers: REGISTERS,
  directives: DIRECTIVES,

  tokenizer: {
    root: [
      [/;.*$/, "comment"],
      [/'[^']*'?/, "string"],
      [/"[^"]*"?/, "string"],
      [/`(?:[^`\\]|\\.)*`?/, "string"],

      // A name followed by a colon at the start of a line defines a label.
      [/^\s*[a-z_.@?$][\w.@?$]*(?=:(?!:))/, "label"],

      [NUMBER_PATTERNS.hexSuffix, "number"],
      [NUMBER_PATTERNS.hexPrefix, "number"],
      [NUMBER_PATTERNS.hexDollar, "number"],
      [NUMBER_PATTERNS.binaryPrefix, "number"],
      [NUMBER_PATTERNS.binarySuffix, "number"],
      [NUMBER_PATTERNS.octal, "number"],
      [NUMBER_PATTERNS.float, "number"],
      [NUMBER_PATTERNS.decimal, "number"],

      // MASM/TASM dot directives (.MODEL, .DATA, .386) and NASM local labels (.loop).
      [/\.[0-9]+p?\b/, "directive"],
      [/\.[a-z_][\w]*/, { cases: { "@dotDirectives": "directive", "@default": "identifier" } }],
      // NASM preprocessor (%define, %macro) and predefined symbols (@DATA, @@).
      [/%[a-z]+\b/, "directive"],
      [/@@|@[fb]\b/, "label"],
      [/@[a-z]+\b/, "directive"],

      [
        /[a-z_?$][\w@?$]*/,
        {
          cases: {
            "@instructions": "instruction",
            "@registers": "register",
            "@directives": "directive",
            "@default": "identifier",
          },
        },
      ],

      [/[,:]/, "delimiter"],
      [/[[\]()]/, "@brackets"],
      [/[+\-*/<>=&|^~!]+/, "operator"],
    ],
  },

  dotDirectives: [
    ".model", ".stack", ".data", ".code", ".const", ".fardata", ".startup", ".exit", ".radix", ".list", ".nolist",
    ".xlist", ".lall", ".sall", ".xall", ".if", ".else", ".elseif", ".endif", ".while", ".endw", ".repeat",
    ".until", ".break", ".continue", ".err", ".errnz", ".mmx", ".xmm", ".k3d", ".text", ".bss", ".rodata",
    ".section", ".globl", ".global", ".byte", ".word", ".long", ".ascii", ".asciz", ".intel_syntax",
  ],
};

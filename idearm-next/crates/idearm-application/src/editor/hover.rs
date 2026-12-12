//! Educational hover content across the whole language: instructions, directives, reserved keywords, registers,
//! number conversions, predefined symbols, interrupt services and the symbols of the project.
//!
//! Instruction, directive and register texts come from the bilingual knowledge corpus. A number and a symbol are
//! described in English, and the facts behind them are given too, so the interface can write them in its own
//! language (ADR-006).

use idearm_language::Language;
use idearm_language::catalog::{self, InstructionInfo};
use idearm_language::index::{ProjectSymbolIndex, SymbolDefinition, SymbolKind};
use idearm_language::knowledge::{Corpus, RegisterEntry, RegisterGroup, SyntaxClass, SyntaxItem};
use idearm_language::lexer::numeric_literal;

use super::symbol_kind_name;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum HoverKind {
    Instruction,
    NumberConversion,
    SymbolInfo,
    /// A problem the editor marked in the text, such as a mistyped mnemonic.
    Diagnostic,
    Directive,
    Register,
    Operator,
    PredefinedSymbol,
    Keyword,
    InterruptService,
    Concept,
}

/// Where a symbol is defined and, while a debugger is paused, its current value.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SymbolFacts {
    pub name: String,
    pub kind: SymbolKind,
    pub file: String,
    pub line: u32,
    pub live_value: Option<i64>,
}

/// What is shown when hovering over a symbol, a mnemonic or a number.
///
/// When a project symbol has the name of an instruction (a user macro called MOV), the symbol is the primary
/// content and `secondary` carries the documentation of the instruction.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HoverInfo {
    pub title: String,
    pub syntax: Option<String>,
    pub description: Option<String>,
    pub flags_table: Option<String>,
    pub example: Option<String>,
    pub kind: HoverKind,
    /// The value of a numeric literal, read as unsigned 64-bit: a full 64-bit mask is `-1`.
    pub number: Option<i64>,
    pub symbol: Option<SymbolFacts>,
    /// The id of the knowledge entry that documents it, when the corpus has one.
    pub knowledge_id: Option<String>,
    pub secondary: Option<Box<HoverInfo>>,
}

impl HoverInfo {
    pub(super) fn new(
        title: impl Into<String>,
        syntax: impl Into<String>,
        description: impl Into<String>,
        flags_table: Option<String>,
        example: Option<String>,
        kind: HoverKind,
    ) -> Self {
        Self {
            title: title.into(),
            syntax: Some(syntax.into()),
            description: Some(description.into()),
            flags_table,
            example,
            kind,
            number: None,
            symbol: None,
            knowledge_id: None,
            secondary: None,
        }
    }

    fn with_secondary(mut self, secondary: HoverInfo) -> Self {
        self.secondary = Some(Box::new(secondary));
        self
    }
}

/// Reads the current value of a variable while a debugger is paused: the file and line that define it and its
/// size in bytes.
pub type VariableEvaluator<'a> = dyn Fn(&str, u32, u32) -> Option<i64> + 'a;

/// The hover content of a word, or `None` when nothing is known about it.
pub fn hover(
    word: &str,
    language: Language,
    index: Option<&ProjectSymbolIndex>,
    evaluator: Option<&VariableEvaluator<'_>>,
) -> Option<HoverInfo> {
    let mut info = describe(word, language, index, evaluator)?;
    link_to_knowledge(&mut info, word);
    Some(info)
}

/// Names the knowledge entry of everything the language defines; a number and a symbol of the project have none.
fn link_to_knowledge(info: &mut HoverInfo, word: &str) {
    if !matches!(
        info.kind,
        HoverKind::NumberConversion | HoverKind::SymbolInfo | HoverKind::Diagnostic
    ) {
        info.knowledge_id = crate::knowledge::entry_id(Corpus::get(), word).map(str::to_owned);
    }
    if let Some(secondary) = &mut info.secondary {
        link_to_knowledge(secondary, word);
    }
}

fn describe(
    word: &str,
    language: Language,
    index: Option<&ProjectSymbolIndex>,
    evaluator: Option<&VariableEvaluator<'_>>,
) -> Option<HoverInfo> {
    let word = word.trim();
    if word.is_empty() {
        return None;
    }

    // A numeric literal starts with a digit, as the assembler reads it: 0Ah is a number, AH a register.
    if let Some(number) = numeric_hover(word, language) {
        return Some(number);
    }

    // A symbol of the project wins over anything the language defines with the same name.
    let instruction = catalog::find(word).map(|info| instruction_hover(&info, language));
    if let Some(symbol) = index.and_then(|index| index.find_definition(word)) {
        let primary = symbol_hover(symbol, evaluator);
        return Some(match instruction.or_else(|| syntax_item_hover(word, language)) {
            Some(secondary) => primary.with_secondary(secondary),
            None => primary,
        });
    }

    instruction
        .or_else(|| punctuation_hover(word, language))
        .or_else(|| syntax_item_hover(word, language))
        .or_else(|| register_hover(word, language))
        .or_else(|| concept_hover(word, language))
}

fn instruction_hover(info: &InstructionInfo, language: Language) -> HoverInfo {
    HoverInfo::new(
        format!("{} — {}", info.mnemonic, info.summary(language)),
        info.syntax_variants.join("\n"),
        info.description(language),
        Some(info.flags.format_table()),
        Some(info.example.clone()),
        HoverKind::Instruction,
    )
}

fn symbol_hover(symbol: &SymbolDefinition, evaluator: Option<&VariableEvaluator<'_>>) -> HoverInfo {
    let live = evaluator
        .filter(|_| symbol.kind == SymbolKind::Variable)
        .and_then(|evaluate| {
            let size = if is_byte_data(&symbol.signature) { 1 } else { 2 };
            evaluate(&symbol.file_path, symbol.line, size)
        });
    let mut description = format!("Defined in {}:{}", symbol.file_path, symbol.line);
    if let Some(live) = live {
        description.push_str(&format!("\n\nLive memory value: 0x{:X} ({live})", live as u64));
    }
    let kind = symbol_kind_name(symbol.kind);
    let syntax = if symbol.signature.is_empty() {
        &symbol.name
    } else {
        &symbol.signature
    };
    HoverInfo {
        symbol: Some(SymbolFacts {
            name: symbol.name.clone(),
            kind: symbol.kind,
            file: symbol.file_path.clone(),
            line: symbol.line,
            live_value: live,
        }),
        ..HoverInfo::new(
            format!("{kind} {}", symbol.name),
            syntax,
            description,
            None,
            None,
            HoverKind::SymbolInfo,
        )
    }
}

/// A variable defined with DB holds bytes; the signature reads "name DB ...".
fn is_byte_data(signature: &str) -> bool {
    signature
        .split_whitespace()
        .nth(1)
        .is_some_and(|directive| directive.eq_ignore_ascii_case("DB"))
}

fn numeric_hover(text: &str, language: Language) -> Option<HoverInfo> {
    let number = numeric_literal::parse(text)?;
    let unsigned = number as u64;
    let hex = format!("0x{unsigned:X}");
    let mut description = format!(
        "Base Conversion:\n  Decimal:     {unsigned}\n  Hexadecimal: {hex}\n  Binary:      {}",
        format_binary(number)
    );
    if (32..=126).contains(&number) {
        description.push_str(&format!("\n  ASCII:       '{}'", number as u8 as char));
    }
    let primary = HoverInfo {
        number: Some(number),
        ..HoverInfo::new(
            format!("Numeric Literal: {text}"),
            format!("{hex} = {unsigned}"),
            description,
            None,
            None,
            HoverKind::NumberConversion,
        )
    };

    // A prominent interrupt vector also gets the documentation of its services.
    let (title, syntax, description, example) = match number {
        0x21 => (
            language.pick(
                "INT 21h — MS-DOS System Services Dispatcher",
                "INT 21h — Despachador de Servicios del Sistema MS-DOS",
            ),
            "mov ah, <servicio>\nint 21h",
            language.pick(
                "Primary MS-DOS interrupt vector. Service function loaded in AH:\n• AH=01h: Read character with echo (AL)\n• AH=02h: Write character (in DL)\n• AH=09h: Write '$'-terminated string (in DS:DX)\n• AH=0Ah: Buffered string input (in DS:DX)\n• AH=4Ch: Terminate program with return code (in AL)",
                "Vector de interrupción principal de MS-DOS. La función se especifica en AH:\n• AH=01h: Leer carácter con eco (AL)\n• AH=02h: Escribir carácter (en DL)\n• AH=09h: Escribir cadena terminada en '$' (en DS:DX)\n• AH=0Ah: Entrada de cadena por búfer (en DS:DX)\n• AH=4Ch: Terminar programa con código de retorno (en AL)",
            ),
            "mov ah, 09h\nmov dx, OFFSET msg\nint 21h",
        ),
        0x10 => (
            language.pick("INT 10h — BIOS Video Services", "INT 10h — Servicios de Video BIOS"),
            "mov ah, <servicio>\nint 10h",
            language.pick(
                "BIOS screen and display services:\n• AH=0Eh: Teletype character output (in AL)\n• AH=00h: Set video mode (in AL, e.g. 03h for 80x25 text)\n• AH=0Fh: Get current video mode",
                "Servicios de pantalla y video de la BIOS:\n• AH=0Eh: Salida de carácter teletipo (en AL)\n• AH=00h: Fijar modo de video (en AL, ej. 03h para texto 80x25)\n• AH=0Fh: Obtener modo de video actual",
            ),
            "mov ah, 0Eh\nmov al, 'A'\nint 10h",
        ),
        0x16 => (
            language.pick("INT 16h — BIOS Keyboard Services", "INT 16h — Servicios de Teclado BIOS"),
            "mov ah, <servicio>\nint 16h",
            language.pick(
                "BIOS keyboard services:\n• AH=00h: Blocking read keystroke (AL=ASCII, AH=scan code)\n• AH=01h: Check keyboard buffer (ZF=1 if empty)",
                "Servicios de teclado directo de la BIOS:\n• AH=00h: Leer pulsación de tecla bloqueante (AL=ASCII, AH=scan code)\n• AH=01h: Comprobar buffer de teclado (ZF=1 si está vacío)",
            ),
            "mov ah, 00h\nint 16h",
        ),
        _ => return Some(primary),
    };
    let service = HoverInfo::new(
        title,
        syntax,
        description,
        None,
        Some(example.to_owned()),
        HoverKind::InterruptService,
    );
    Some(primary.with_secondary(service))
}

/// The corpus item for a token, also tried with and without the `.` of a MASM directive and the `%` of a NASM one.
pub(crate) fn find_syntax_item<'a>(corpus: &'a Corpus, token: &str) -> Option<&'a SyntaxItem> {
    let other_spelling = |marker: char| match token.strip_prefix(marker) {
        Some(bare) => corpus.find_syntax_item(bare),
        None => corpus.find_syntax_item(&format!("{marker}{token}")),
    };
    corpus
        .find_syntax_item(token)
        .or_else(|| other_spelling('.'))
        .or_else(|| other_spelling('%'))
}

fn syntax_item_hover(token: &str, language: Language) -> Option<HoverInfo> {
    let item = find_syntax_item(Corpus::get(), token)?;
    let kind = match item.syntax_class {
        SyntaxClass::Directive | SyntaxClass::Preprocessor => HoverKind::Directive,
        SyntaxClass::Operator => HoverKind::Operator,
        SyntaxClass::PredefinedSymbol => HoverKind::PredefinedSymbol,
        SyntaxClass::Punctuation | SyntaxClass::SegmentOverride => HoverKind::Keyword,
    };
    let syntax = if item.example.trim().is_empty() {
        &item.token
    } else {
        item.example.lines().next().unwrap_or(&item.token)
    };
    Some(HoverInfo::new(
        format!("{} — {}", item.token, language.pick(&item.summary_en, &item.summary_es)),
        syntax,
        language.pick(&item.description_en, &item.description_es),
        None,
        Some(item.example.clone()),
        kind,
    ))
}

fn register_hover(token: &str, language: Language) -> Option<HoverInfo> {
    let corpus = Corpus::get();
    let upper = token.to_uppercase();
    let register = corpus.find_register(&upper)?;
    let view = register
        .views
        .iter()
        .find(|view| view.name.eq_ignore_ascii_case(&upper));
    let name = view.map_or(&register.name, |view| &view.name);
    let bits = view.map_or(register.size_bits, |view| view.size_bits);
    let spanish = language == Language::Spanish;

    let mut description = String::new();
    let parent = register.parent_id.as_deref().filter(|parent| !parent.trim().is_empty());
    if let Some(view) = view.filter(|view| !view.name.eq_ignore_ascii_case(&register.name)) {
        let (container, offset) = (&register.name, view.offset_bits);
        description.push_str(&if spanish {
            format!(
                "Subregistro de {bits} bits perteneciente al contenedor {container} (desplazamiento bit {offset}).\n\n"
            )
        } else {
            format!("{bits}-bit subregister of container {container} (bit offset {offset}).\n\n")
        });
    } else if let Some(parent) = parent {
        let container = parent.replace("x86.reg.", "").to_uppercase();
        description.push_str(&if spanish {
            format!("Subregistro de {bits} bits perteneciente al contenedor {container}.\n\n")
        } else {
            format!("{bits}-bit subregister of container {container}.\n\n")
        });
    }
    description.push_str(corpus.localize(&register.conventional_use, language));
    if !register.write_semantics.trim().is_empty() {
        description.push_str("\n\n");
        description.push_str(language.pick("Write semantics: ", "Semántica de escritura: "));
        description.push_str(corpus.localize(&register.write_semantics, language));
    }

    let summary = match register_summary(name, language) {
        Some(summary) => summary.to_owned(),
        None if spanish => format!("{bits} bits · {}", register.group.name()),
        None => format!("{bits}-bit · {}", register.group.name()),
    };
    Some(HoverInfo::new(
        format!("{name} — {summary}"),
        register_family(name, register, language),
        description,
        name.contains("FLAG").then(|| FLAGS_TABLE.to_owned()),
        Some(register_example(name)),
        HoverKind::Register,
    ))
}

fn punctuation_hover(token: &str, language: Language) -> Option<HoverInfo> {
    let (title, syntax, description, example, kind) = match token {
        ":" => (
            language.pick(": — Colon operator in x86 Assembly", ": — Operador de dos puntos en ensamblador x86"),
            "etiqueta:  |  ES:[DI]  |  CS:IP (notación)  |  DX:AX (pareja)",
            language.pick(
                "In x86 Assembly, the colon serves multiple distinct roles depending on context:\n\
                 1. Label terminator: 'loop:' defines a jump or call target.\n\
                 2. Segment override: 'ES:[DI]' specifies an explicit segment register in memory.\n\
                 3. Explanatory notation: 'CS:IP' or '1000:0100' denotes a logical segment:offset address.\n\
                 4. Register pair: 'DX:AX' denotes a concatenated double-width value (e.g. in MUL/DIV).",
                "En ensamblador x86, los dos puntos cumplen varias funciones según el contexto:\n\
                 1. Terminador de etiqueta: 'bucle:' define un destino de salto o llamada.\n\
                 2. Prefijo de segmento: 'ES:[DI]' especifica un registro de segmento explícito en memoria.\n\
                 3. Notación explicativa: 'CS:IP' o '1000:0100' denota una dirección lógica segmento:desplazamiento.\n\
                 4. Pareja de registros: 'DX:AX' denota un valor concatenado de doble ancho (p. ej. en MUL/DIV).",
            ),
            "bucle:\n    mov ax, es:[di]\n    loop bucle",
            HoverKind::Keyword,
        ),
        "[" | "]" | "[]" => (
            language.pick(
                "[ ] — Memory indirection brackets",
                "[ ] — Corchetes de direccionamiento indirecto / memoria",
            ),
            "[ registro_base + registro_indice + desplazamiento ]",
            language.pick(
                "Square brackets indicate memory dereference at the calculated effective address.\n\
                 • In 16-bit real mode, only BX, BP, SI, and DI can be used inside brackets.\n\
                 • BX and BP act as base registers (BX defaults to DS, BP defaults to SS).\n\
                 • SI and DI act as index registers.\n\
                 • Valid 16-bit forms: [bx], [bp], [si], [di], [bx+si], [bx+di], [bp+si], [bp+di], plus optional displacement.",
                "Los corchetes indican acceso al contenido almacenado en memoria en la dirección efectiva calculada.\n\
                 • En modo real de 16 bits, sólo BX, BP, SI y DI son válidos dentro de corchetes.\n\
                 • BX y BP actúan como registros base (BX usa DS por omisión, BP usa SS).\n\
                 • SI y DI actúan como registros índice.\n\
                 • Combinaciones válidas: [bx], [bp], [si], [di], [bx+si], [bx+di], [bp+si], [bp+di], más desplazamiento opcional.",
            ),
            "mov ax, [bx+si+4]\nmov [di], al",
            HoverKind::Operator,
        ),
        "$" => (
            language.pick(
                "$ — Current location counter / DOS string terminator",
                "$ — Contador de posición actual / Terminador de cadena DOS",
            ),
            "longitud EQU $ - mensaje  |  msg DB 'Hola$', 0",
            language.pick(
                "The '$' symbol serves two primary roles:\n\
                 1. In assembly expressions: represents the current segment offset. '$ - label' calculates length in bytes.\n\
                 2. In MS-DOS services (INT 21h, AH=09h): serves as the string termination sentinel (ASCII 24h).",
                "El símbolo '$' tiene dos usos fundamentales:\n\
                 1. En expresiones de ensamblado: representa el desplazamiento actual en el segmento. '$ - etiqueta' calcula la longitud en bytes.\n\
                 2. En servicios MS-DOS (INT 21h, AH=09h): actúa como carácter centinela de fin de cadena (ASCII 24h).",
            ),
            "mensaje DB 'Hola Mundo$', 0\nlongitud EQU $ - mensaje",
            HoverKind::PredefinedSymbol,
        ),
        _ => return None,
    };
    Some(HoverInfo::new(
        title,
        syntax,
        description,
        None,
        Some(example.to_owned()),
        kind,
    ))
}

fn concept_hover(token: &str, language: Language) -> Option<HoverInfo> {
    let suffix = format!(".{}", token.to_lowercase());
    let concept = Corpus::get()
        .concepts()
        .iter()
        .find(|c| c.id.eq_ignore_ascii_case(token) || c.id.ends_with(&suffix))?;
    Some(HoverInfo::new(
        language.pick(&concept.title_en, &concept.title_es),
        &concept.category,
        language.pick(&concept.content_en, &concept.content_es),
        None,
        None,
        HoverKind::Concept,
    ))
}

/// What a well-known register is for, in one line; `None` for the registers without a hand-written summary.
fn register_summary(name: &str, language: Language) -> Option<&'static str> {
    let (english, spanish) = match name.to_uppercase().as_str() {
        "AX" => (
            "16-bit Primary Accumulator Register (AH:AL)",
            "Registro acumulador principal de 16 bits (AH:AL)",
        ),
        "AH" => (
            "High 8-bit accumulator register (bits 15..8 of AX, DOS services)",
            "Byte alto de 8 bits del acumulador (bits 15..8 de AX, servicios DOS)",
        ),
        "AL" => (
            "Low 8-bit accumulator register (bits 7..0 of AX, return code)",
            "Byte bajo de 8 bits del acumulador (bits 7..0 de AX, código de retorno)",
        ),
        "BX" => (
            "16-bit Base Register (memory addressing [BX])",
            "Registro base de 16 bits (direccionamiento de memoria [BX])",
        ),
        "BH" => (
            "High 8-bit base register (bits 15..8 of BX)",
            "Byte alto de 8 bits del registro base (bits 15..8 de BX)",
        ),
        "BL" => (
            "Low 8-bit base register (bits 7..0 of BX)",
            "Byte bajo de 8 bits del registro base (bits 7..0 de BX)",
        ),
        "CX" => (
            "16-bit Counter Register (LOOP instructions and bit shifts)",
            "Registro contador de 16 bits (bucles LOOP y desplazamientos de bits)",
        ),
        "CH" => (
            "High 8-bit counter register (bits 15..8 of CX)",
            "Byte alto de 8 bits del contador (bits 15..8 de CX)",
        ),
        "CL" => (
            "Low 8-bit counter register (shift count for SHL, SHR, ROL, ROR)",
            "Byte bajo de 8 bits del contador (conteo para SHL, SHR, ROL, ROR)",
        ),
        "DX" => (
            "16-bit Data Register (I/O ports, DX:AX multiply/divide, INT 21h)",
            "Registro de datos de 16 bits (puertos de E/S, multiplicación DX:AX, INT 21h)",
        ),
        "DH" => (
            "High 8-bit data register (bits 15..8 of DX)",
            "Byte alto de 8 bits de datos (bits 15..8 de DX)",
        ),
        "DL" => (
            "Low 8-bit data register (bits 7..0 of DX, char output in INT 21h AH=02h)",
            "Byte bajo de 8 bits de datos (bits 7..0 de DX, salida de carácter en INT 21h AH=02h)",
        ),
        "SI" => (
            "16-bit Source Index Register ([BX+SI] addressing, DS:SI strings)",
            "Registro índice fuente de 16 bits (direccionamiento [BX+SI] y cadenas DS:SI)",
        ),
        "DI" => (
            "16-bit Destination Index Register ([BX+DI] addressing, ES:DI strings)",
            "Registro índice destino de 16 bits (direccionamiento [BX+DI] y cadenas ES:DI)",
        ),
        "BP" => (
            "16-bit Base Pointer Register (SS:BP stack frame and parameters)",
            "Registro puntero base de 16 bits (marco de pila SS:BP y parámetros)",
        ),
        "SP" => (
            "16-bit Stack Pointer Register (SS:SP stack top)",
            "Registro puntero de pila de 16 bits (cima de la pila SS:SP)",
        ),
        "CS" => (
            "16-bit Code Segment Register (base for CS:IP)",
            "Registro de segmento de código de 16 bits (base para CS:IP)",
        ),
        "DS" => (
            "16-bit Data Segment Register (base for global variables)",
            "Registro de segmento de datos de 16 bits (base para variables globales)",
        ),
        "SS" => (
            "16-bit Stack Segment Register (base for stack and local variables)",
            "Registro de segmento de pila de 16 bits (base para pila y variables locales)",
        ),
        "ES" => (
            "16-bit Extra Segment Register (destination for string ops ES:DI)",
            "Registro de segmento extra de 16 bits (destino de cadenas ES:DI)",
        ),
        "FS" | "GS" => (
            "16-bit Additional Segment Register (introduced in 80386)",
            "Registro de segmento adicional de 16 bits (introducido en 80386)",
        ),
        "IP" => (
            "16-bit Instruction Pointer (offset of next instruction)",
            "Puntero de instrucción de 16 bits (desplazamiento de próxima instrucción)",
        ),
        "FLAGS" => (
            "16-bit Status and Control Flags Register (CF, ZF, SF, OF...)",
            "Registro de banderas de estado y control de 16 bits (CF, ZF, SF, OF...)",
        ),
        "EAX" => (
            "32-bit Extended Accumulator Register (80386+)",
            "Registro acumulador extendido de 32 bits (80386+)",
        ),
        "EBX" => (
            "32-bit Extended Base Register (80386+)",
            "Registro base extendido de 32 bits (80386+)",
        ),
        "ECX" => (
            "32-bit Extended Counter Register (80386+)",
            "Registro contador extendido de 32 bits (80386+)",
        ),
        "EDX" => (
            "32-bit Extended Data Register (80386+)",
            "Registro de datos extendido de 32 bits (80386+)",
        ),
        "ESI" => (
            "32-bit Extended Source Index Register (80386+)",
            "Registro índice fuente extendido de 32 bits (80386+)",
        ),
        "EDI" => (
            "32-bit Extended Destination Index Register (80386+)",
            "Registro índice destino extendido de 32 bits (80386+)",
        ),
        "EBP" => (
            "32-bit Extended Base Pointer Register (80386+)",
            "Registro puntero base extendido de 32 bits (80386+)",
        ),
        "ESP" => (
            "32-bit Extended Stack Pointer Register (80386+)",
            "Registro puntero de pila extendido de 32 bits (80386+)",
        ),
        "EIP" => (
            "32-bit Extended Instruction Pointer (80386+)",
            "Puntero de instrucción extendido de 32 bits (80386+)",
        ),
        "EFLAGS" => (
            "32-bit Extended Flags Register (80386+)",
            "Registro de banderas extendidas de 32 bits (80386+)",
        ),
        "RAX" => (
            "64-bit Accumulator Register (x86-64)",
            "Registro acumulador de 64 bits (x86-64)",
        ),
        "RBX" => ("64-bit Base Register (x86-64)", "Registro base de 64 bits (x86-64)"),
        "RCX" => (
            "64-bit Counter Register / Argument 1 in Win64 (x86-64)",
            "Registro contador de 64 bits / argumento 1 en Win64 (x86-64)",
        ),
        "RDX" => (
            "64-bit Data Register / Argument 2 in Win64 (x86-64)",
            "Registro de datos de 64 bits / argumento 2 en Win64 (x86-64)",
        ),
        "RSI" => (
            "64-bit Source Index Register (x86-64)",
            "Registro índice fuente de 64 bits (x86-64)",
        ),
        "RDI" => (
            "64-bit Destination Index Register (x86-64)",
            "Registro índice destino de 64 bits (x86-64)",
        ),
        "RBP" => (
            "64-bit Base Pointer Register (x86-64)",
            "Registro puntero base de 64 bits (x86-64)",
        ),
        "RSP" => (
            "64-bit Stack Pointer Register (x86-64)",
            "Registro puntero de pila de 64 bits (x86-64)",
        ),
        "RIP" => (
            "64-bit Instruction Pointer (RIP-relative addressing)",
            "Puntero de instrucción de 64 bits (direccionamiento relativo a RIP)",
        ),
        "RFLAGS" => (
            "64-bit Flags Register (x86-64)",
            "Registro de banderas de 64 bits (x86-64)",
        ),
        _ => return None,
    };
    Some(language.pick(english, spanish))
}

/// The registers that share storage with this one, widest first.
fn register_family(name: &str, register: &RegisterEntry, language: Language) -> String {
    let family = match name.to_uppercase().as_str() {
        "AX" | "AH" | "AL" | "EAX" | "RAX" => "RAX [64] > EAX [32] > AX [16] > AH [15..8] : AL [7..0]",
        "BX" | "BH" | "BL" | "EBX" | "RBX" => "RBX [64] > EBX [32] > BX [16] > BH [15..8] : BL [7..0]",
        "CX" | "CH" | "CL" | "ECX" | "RCX" => "RCX [64] > ECX [32] > CX [16] > CH [15..8] : CL [7..0]",
        "DX" | "DH" | "DL" | "EDX" | "RDX" => "RDX [64] > EDX [32] > DX [16] > DH [15..8] : DL [7..0]",
        "SI" | "ESI" | "RSI" => "RSI [64] > ESI [32] > SI [16] > SIL [7..0]",
        "DI" | "EDI" | "RDI" => "RDI [64] > EDI [32] > DI [16] > DIL [7..0]",
        "BP" | "EBP" | "RBP" => "RBP [64] > EBP [32] > BP [16] > BPL [7..0]",
        "SP" | "ESP" | "RSP" => "RSP [64] > ESP [32] > SP [16] > SPL [7..0]",
        _ if register.group == RegisterGroup::Segment => {
            let formula = language.pick(
                "Segment register (Physical address = Segment * 16 + Offset)",
                "Segmento (Dirección física = Segmento * 16 + Desplazamiento)",
            );
            return format!("{} (16 bits) · {formula}", register.name);
        }
        _ => {
            return format!(
                "{} ({}-bit, {})",
                register.name,
                register.size_bits,
                register.group.name()
            );
        }
    };
    family.to_owned()
}

const FLAGS_TABLE: &str = "\
Bit  | Flag | Meaning
-----+------+--------------------------------
0    | CF   | Carry Flag (Acarreo no firmado)
2    | PF   | Parity Flag (Paridad en byte bajo)
4    | AF   | Auxiliary Carry (Acarreo BCD)
6    | ZF   | Zero Flag (Resultado cero)
7    | SF   | Sign Flag (Signo, bit más significativo)
8    | TF   | Trap Flag (Paso a paso)
9    | IF   | Interrupt Enable Flag (Interrupciones)
10   | DF   | Direction Flag (Dirección de cadenas)
11   | OF   | Overflow Flag (Desbordamiento con signo)";

fn register_example(name: &str) -> String {
    let example = match name.to_uppercase().as_str() {
        "AX" | "DS" => "mov ax, @data\nmov ds, ax",
        "AH" => "mov ah, 09h\nint 21h",
        "AL" => "mov al, 0\nmov ah, 4ch\nint 21h",
        "BX" => "mov bx, OFFSET tabla\nmov al, [bx]",
        "CX" => "mov cx, 10\nbucle:\n    loop bucle",
        "CL" => "mov cl, 4\nshl ax, cl",
        "DX" => "mov dx, OFFSET mensaje\nmov ah, 09h\nint 21h",
        "SI" => "mov si, OFFSET origen\nlodsb",
        "DI" => "mov di, OFFSET destino\nstosb",
        "BP" => "push bp\nmov bp, sp\nmov ax, [bp+4]",
        "SP" => "push ax\npop bx",
        "CS" => "jmp far ptr destino",
        "SS" => "mov ax, @data\nmov ss, ax\nmov sp, 0100h",
        "ES" => "mov ax, @data\nmov es, ax",
        "FLAGS" | "EFLAGS" | "RFLAGS" => "pushf\npop ax",
        "EAX" => "mov eax, 12345678h",
        "RAX" => "mov rax, 60  ; sys_exit\nsyscall",
        _ => return format!("mov {}, 0", name.to_lowercase()),
    };
    example.to_owned()
}

/// Binary digits in groups of four, with the assembler's `b` suffix: `100 1100b`. The number is read as unsigned.
pub fn format_binary(number: i64) -> String {
    let digits = format!("{:b}", number as u64);
    let mut text = String::with_capacity(digits.len() + digits.len() / 4 + 1);
    for (at, digit) in digits.chars().enumerate() {
        if at > 0 && (digits.len() - at) % 4 == 0 {
            text.push(' ');
        }
        text.push(digit);
    }
    text.push('b');
    text
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::editor::tests::sample_index;

    fn hover_of(word: &str, language: Language) -> Option<HoverInfo> {
        hover(word, language, Some(&ProjectSymbolIndex::default()), None)
    }

    fn description(info: &HoverInfo) -> &str {
        info.description.as_deref().unwrap_or_default()
    }

    #[test]
    fn translates_instructions_and_converts_numbers() {
        let index = sample_index();
        let instruction = hover("INT", Language::from_code("es_ES"), Some(&index), None).unwrap();
        assert_eq!(instruction.kind, HoverKind::Instruction);
        assert!(description(&instruction).contains("interrupción"));

        let number = hover("4Ch", Language::from_code("en_US"), Some(&index), None).unwrap();
        assert_eq!(number.kind, HoverKind::NumberConversion);
        assert!(description(&number).contains("Decimal:     76"));
        assert!(description(&number).contains("ASCII:       'L'"));
    }

    /// Hovering over AH showed "Numeric literal AH = 10": a trailing h made any hex-looking word a number.
    #[test]
    fn registers_and_labels_are_not_numbers() {
        let index = sample_index();
        for word in ["AH", "BH", "ch", "each", "DB", "cafe"] {
            let found = hover(word, Language::English, Some(&index), None);
            assert!(
                found
                    .as_ref()
                    .is_none_or(|info| info.kind != HoverKind::NumberConversion),
                "{word} -> {found:?}"
            );
        }
    }

    #[test]
    fn numbers_carry_their_value_for_the_user_interface() {
        let info = hover_of("0Ah", Language::Spanish).unwrap();
        assert_eq!(info.kind, HoverKind::NumberConversion);
        assert_eq!(info.number, Some(10));
        assert_eq!(info.syntax.as_deref(), Some("0xA = 10"));
    }

    /// A value above the signed 64-bit range had no hover, so a full 64-bit mask showed nothing.
    #[test]
    fn sixty_four_bit_literals_show_their_unsigned_value() {
        let info = hover_of("0FFFFFFFFFFFFFFFFh", Language::English).unwrap();
        assert_eq!(info.kind, HoverKind::NumberConversion);
        assert_eq!(
            info.syntax.as_deref(),
            Some("0xFFFFFFFFFFFFFFFF = 18446744073709551615")
        );
    }

    #[test]
    fn nasm_prefix_literals_are_numbers() {
        assert_eq!(hover_of("0b101", Language::English).unwrap().number, Some(5));
        assert_eq!(hover_of("0o17", Language::English).unwrap().number, Some(15));
    }

    #[test]
    fn a_project_symbol_wins_over_an_instruction_which_becomes_the_secondary_card() {
        let mut index = sample_index();
        // The user defines a macro called MOV.
        index.update_file(
            "src/macros.inc",
            "MOV MACRO dest, src\n    push src\n    pop dest\nENDM\n",
        );

        let info = hover("MOV", Language::Spanish, Some(&index), None).unwrap();

        assert_eq!(info.kind, HoverKind::SymbolInfo);
        assert!(info.title.contains("MACRO MOV"), "{}", info.title);
        let symbol = info.symbol.as_ref().expect("the facts of the symbol");
        assert_eq!(symbol.name, "MOV");
        assert_eq!(symbol.file, "src/macros.inc");
        let secondary = info
            .secondary
            .as_deref()
            .expect("the instruction as the secondary card");
        assert_eq!(secondary.kind, HoverKind::Instruction);
        assert!(secondary.title.contains("MOV"));
        assert!(description(secondary).contains("Copia"));
    }

    #[test]
    fn a_variable_shows_its_live_value_while_a_debugger_is_paused() {
        let index = sample_index();
        let evaluate = |file: &str, line: u32, size: u32| {
            assert_eq!((file, line, size), ("src/main.asm", 3, 2));
            Some(0x1F)
        };
        let info = hover("counter", Language::English, Some(&index), Some(&evaluate)).unwrap();
        assert_eq!(info.symbol.as_ref().unwrap().live_value, Some(31));
        assert!(
            description(&info).ends_with("Live memory value: 0x1F (31)"),
            "{}",
            description(&info)
        );
    }

    #[test]
    fn reserved_words_and_directives_have_educational_hover() {
        let tokens = [
            "PROC", "ENDP", "OFFSET", "@DATA", ".MODEL", "MODEL", "SEGMENT", "ENDS", "ASSUME", "EQU", "ORG", "DB",
            "DW", "MACRO", "ENDM", "PUBLIC", "EXTRN", "PTR", "PAGE", "TITLE", "INCLUDE", "%INCLUDE", "TIMES", "ALIGN",
            "EVEN", "GLOBAL",
        ];
        for token in tokens {
            let spanish = hover_of(token, Language::Spanish).unwrap_or_else(|| panic!("no Spanish hover for {token}"));
            assert!(
                !description(&spanish).trim().is_empty(),
                "empty description for {token}"
            );
            assert!(
                matches!(
                    spanish.kind,
                    HoverKind::Directive | HoverKind::Operator | HoverKind::PredefinedSymbol | HoverKind::Keyword
                ),
                "expected a syntax kind for {token} but was {:?}",
                spanish.kind
            );
            let english = hover_of(token, Language::English).unwrap_or_else(|| panic!("no English hover for {token}"));
            assert!(
                !description(&english).trim().is_empty(),
                "empty description for {token}"
            );
        }
    }

    #[test]
    fn registers_have_rich_educational_details() {
        let ax = hover_of("AX", Language::Spanish).unwrap();
        assert_eq!(ax.kind, HoverKind::Register);
        assert!(ax.title.contains("AX"));
        assert!(
            ax.syntax
                .as_deref()
                .unwrap()
                .contains("RAX [64] > EAX [32] > AX [16] > AH [15..8] : AL [7..0]")
        );
        assert!(ax.example.is_some());

        // A view of a wider register.
        let ah = hover_of("AH", Language::Spanish).unwrap();
        assert_eq!(ah.kind, HoverKind::Register);
        assert!(ah.title.contains("AH"));
        assert!(
            description(&ah).contains("Subregistro de 8 bits"),
            "{}",
            description(&ah)
        );

        let ds = hover_of("DS", Language::Spanish).unwrap();
        assert_eq!(ds.kind, HoverKind::Register);
        assert!(
            ds.syntax
                .as_deref()
                .unwrap()
                .contains("Dirección física = Segmento * 16 + Desplazamiento")
        );

        let flags = hover_of("FLAGS", Language::Spanish).unwrap();
        assert_eq!(flags.kind, HoverKind::Register);
        let table = flags.flags_table.as_deref().expect("the bits of FLAGS");
        for flag in ["CF", "ZF", "SF", "OF"] {
            assert!(table.contains(flag), "{flag} is missing");
        }

        let rax = hover_of("RAX", Language::English).unwrap();
        assert_eq!(rax.kind, HoverKind::Register);
        assert!(rax.title.contains("64-bit"));
    }

    #[test]
    fn special_punctuation_has_educational_hover() {
        let colon = hover_of(":", Language::Spanish).unwrap();
        assert!(colon.title.contains(':'));
        assert!(description(&colon).contains("Terminador de etiqueta"));
        assert!(description(&colon).contains("Prefijo de segmento"));
        assert!(description(&colon).contains("DX:AX"));
        assert!(description(&hover_of(":", Language::English).unwrap()).contains("Segment override"));

        let open = hover_of("[", Language::Spanish).unwrap();
        assert_eq!(open.kind, HoverKind::Operator);
        assert!(description(&open).contains("corchetes"));
        assert!(description(&open).contains("BX, BP, SI y DI"));
        let close = hover_of("]", Language::English).unwrap();
        assert_eq!(close.kind, HoverKind::Operator);
        assert!(description(&close).contains("Square brackets"));

        let dollar = hover_of("$", Language::Spanish).unwrap();
        assert_eq!(dollar.kind, HoverKind::PredefinedSymbol);
        assert!(description(&dollar).contains("desplazamiento actual"));
        assert!(description(&dollar).contains("INT 21h, AH=09h"));
    }

    #[test]
    fn interrupt_numbers_carry_their_services_as_the_secondary_card() {
        let service = |word: &str, language| {
            let info = hover_of(word, language).unwrap();
            assert_eq!(info.kind, HoverKind::NumberConversion);
            let secondary = *info
                .secondary
                .clone()
                .unwrap_or_else(|| panic!("no secondary card for {word}"));
            assert_eq!(secondary.kind, HoverKind::InterruptService);
            (info, secondary)
        };

        let (dos, services) = service("21h", Language::Spanish);
        assert_eq!(dos.number, Some(33));
        assert!(services.title.contains("INT 21h"));
        assert!(description(&services).contains("AH=09h"));
        assert!(description(&services).contains("AH=4Ch"));

        let (_, video) = service("10h", Language::English);
        assert!(video.title.contains("INT 10h"));
        assert!(description(&video).contains("AH=0Eh"));

        let (_, keyboard) = service("16h", Language::Spanish);
        assert!(keyboard.title.contains("INT 16h"));
        assert!(description(&keyboard).contains("AH=00h"));
    }

    #[test]
    fn groups_binary_digits_in_fours() {
        assert_eq!(format_binary(0x4C), "100 1100b");
        assert_eq!(format_binary(0), "0b");
    }
}

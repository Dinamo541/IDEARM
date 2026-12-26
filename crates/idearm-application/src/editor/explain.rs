//! Pedagogical explanations of a selection: an instruction taken apart into its mnemonic, operands and addressing
//! mode, the meanings of a colon, an interrupt call, or a symbol of the project.

use idearm_language::Language;
use idearm_language::catalog;
use idearm_language::index::ProjectSymbolIndex;
use idearm_language::knowledge::CompatibilityContext;
use idearm_language::lexer::AssemblyLexer;
use idearm_language::model::{InstructionNode, ParsedOperand};
use idearm_language::parser::{AssemblyParser, operands};

use super::hover::{HoverInfo, HoverKind};
use super::{symbol_kind_name, utf16_len};

/// A node of the explanation tree. Columns are 1-based and the end column is exclusive.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ExplanationNode {
    pub title: String,
    pub role: &'static str,
    pub summary: String,
    pub details: String,
    pub start_column: u32,
    pub end_column: u32,
    /// Documentation notation, such as `DS:DX`, that no assembler accepts as written.
    pub notation_not_code: bool,
    pub assemblable_syntax: bool,
    pub children: Vec<ExplanationNode>,
}

impl ExplanationNode {
    fn new(
        title: impl Into<String>,
        role: &'static str,
        summary: impl Into<String>,
        details: impl Into<String>,
        start_column: u32,
        end_column: u32,
    ) -> Self {
        Self {
            title: title.into(),
            role,
            summary: summary.into(),
            details: details.into(),
            start_column,
            end_column,
            notation_not_code: false,
            assemblable_syntax: false,
            children: Vec::new(),
        }
    }

    fn notation(mut self) -> Self {
        self.notation_not_code = true;
        self
    }

    fn assemblable(mut self) -> Self {
        self.assemblable_syntax = true;
        self
    }

    /// The node as hover content, with its first child as the secondary card.
    pub fn to_hover_info(&self) -> HoverInfo {
        let description = if self.details.trim().is_empty() {
            self.summary.clone()
        } else {
            format!("{}\n\n{}", self.summary, self.details)
        };
        HoverInfo {
            secondary: self.children.first().map(|child| Box::new(child.to_hover_info())),
            ..HoverInfo::new(
                &self.title,
                format!("[{}]", self.role),
                description,
                None,
                None,
                HoverKind::Instruction,
            )
        }
    }
}

/// What to explain and where it is.
#[derive(Debug, Clone, Copy)]
pub struct ExplainRequest<'a> {
    pub text: &'a str,
    /// Where the text starts, which positions the parts of a lone operand.
    pub line: u32,
    pub column: u32,
    pub language: Language,
    /// The target of the project. Carried for the caller's convenience; no explanation depends on it yet.
    pub context: Option<&'a CompatibilityContext>,
    pub symbol_index: Option<&'a ProjectSymbolIndex>,
}

/// Explains a selection that stands on its own, with no project around it.
pub fn explain_selection(
    selection: &str,
    language: Language,
    context: Option<&CompatibilityContext>,
) -> Option<ExplanationNode> {
    explain(&ExplainRequest {
        text: selection,
        line: 1,
        column: 1,
        language,
        context,
        symbol_index: None,
    })
}

/// Explains a piece of source, or returns `None` when it is not something there is an explanation for.
pub fn explain(request: &ExplainRequest<'_>) -> Option<ExplanationNode> {
    let raw = request.text.trim();
    if raw.is_empty() {
        return None;
    }
    let language = request.language;
    let whole = (1, 1 + utf16_len(raw));

    // The colon notations: DS:DX, DX:AX, a label and ES:[DI].
    if let Some(colon) = colon_notation(raw, language) {
        return Some(colon);
    }

    // "21h" inside "int 21h" is the DOS dispatcher, not a number.
    if let Some(interrupt) = interrupt_call(raw, language) {
        return Some(interrupt);
    }

    // A symbol of the project wins over an instruction of the same name, which becomes a note.
    let symbol = request
        .symbol_index
        .filter(|_| !raw.contains(' ') && !raw.contains(','))
        .and_then(|index| index.find_definition(raw));
    if let Some(symbol) = symbol {
        let defined = language.pick("Symbol defined in ", "Símbolo definido en ");
        let mut node = ExplanationNode::new(
            &symbol.name,
            "USER_SYMBOL",
            format!("{} (Proyecto)", symbol_kind_name(symbol.kind)),
            format!("{defined}{}:{}", symbol.file_path, symbol.line),
            whole.0,
            whole.1,
        )
        .assemblable();
        if let Some(homonym) = catalog::find(raw) {
            let note = language.pick("Note: Instruction also exists ", "Nota: También existe la instrucción ");
            node.children.push(ExplanationNode::new(
                format!("{note}{}", homonym.mnemonic),
                "HOMONYM_INSTRUCTION",
                homonym.summary(language),
                homonym.description(language),
                whole.0,
                whole.1,
            ));
        }
        return Some(node);
    }

    // A whole instruction statement.
    let ast = AssemblyParser::default().parse(&format!("{raw}\n"));
    if let Some(instruction) = ast.instructions.first() {
        return Some(instruction_explanation(instruction, raw, language));
    }

    // A lone operand.
    match operands::parse_operand(raw, request.line, request.column) {
        ParsedOperand::Unknown(_) => None,
        operand => Some(operand_explanation(&operand, language, None)),
    }
}

fn is_any(text: &str, words: &[&str]) -> bool {
    words.iter().any(|word| word.eq_ignore_ascii_case(text))
}

fn colon_notation(text: &str, language: Language) -> Option<ExplanationNode> {
    let end = 1 + utf16_len(text);

    if is_any(text, &["DS:DX", "CS:IP", "SS:SP", "ES:DI", "ES:BX"]) {
        let summary = language.pick(
            "Logical address notation (segment:offset) · Notation, NOT code",
            "Notación de dirección lógica (segmento:desplazamiento) · Notación, NO es código",
        );
        let details = language.pick(
            "Describes the logical address of a memory buffer or structure. This is documentation NOTATION, not assemblable code. Both registers must be loaded separately (e.g. MOV AX, @DATA / MOV DS, AX and LEA DX, BUFFER). The colon represents segment:offset separation, not concatenation.",
            "Describe la dirección lógica de una zona o estructura de memoria. Esto NO es código ensamblable ni existe una instrucción con esta sintaxis. Los dos registros deben cargarse por separado (por ejemplo, MOV AX, @DATA / MOV DS, AX y LEA DX, BUFFER). Los dos puntos aquí representan la convención segmento:desplazamiento de la documentación, no concatenación.",
        );
        let node = ExplanationNode::new(
            text.to_uppercase(),
            "LOGICAL_ADDRESS_NOTATION",
            summary,
            details,
            1,
            end,
        );
        return Some(node.notation());
    }

    if is_any(text, &["DX:AX", "EDX:EAX", "RDX:RAX"]) {
        let summary = language.pick(
            "Register pair notation · Notation, NOT code",
            "Notación de pareja de registros · Notación, NO es código",
        );
        let details = language.pick(
            "Describes a combined value split between two registers (high half in first register, low half in second), used in multiplication and division (IMUL, DIV). This is documentation notation, not assemblable code.",
            "Describe un único valor repartido entre dos registros (la parte alta en el primer registro y la parte baja en el segundo), empleado por instrucciones como IMUL, MUL o DIV. No es un operando ni código ensamblable; para manipular el valor se operan ambos registros por separado. Los dos puntos no representan concatenación.",
        );
        let node = ExplanationNode::new(text.to_uppercase(), "REGISTER_PAIR_NOTATION", summary, details, 1, end);
        return Some(node.notation());
    }

    if let Some(segment) = segment_override(text) {
        let segment = segment.to_uppercase();
        let summary = language.pick(
            "Segment override · Assemblable syntax",
            "Sobreescritura de segmento · Sintaxis ensamblable",
        );
        let details = match language {
            Language::English => format!(
                "Explicitly instructs the processor to access memory using segment {segment} instead of the default segment. This is valid assemblable syntax generating a 1-byte machine code prefix."
            ),
            Language::Spanish => format!(
                "Indica explícitamente al procesador que acceda a memoria usando el segmento {segment} en lugar del segmento asignado por omisión. Es sintaxis ensamblable válida y genera un prefijo de segmento (segment override prefix) de 1 byte en código máquina."
            ),
        };
        let node = ExplanationNode::new(text, "SEGMENT_OVERRIDE_SYNTAX", summary, details, 1, end);
        return Some(node.assemblable());
    }

    if let Some(label) = label_definition(text) {
        let summary = language.pick(
            "Label definition · Assemblable syntax",
            "Definición de etiqueta · Sintaxis ensamblable",
        );
        let details = match language {
            Language::English => format!(
                "Assigns the symbolic label '{label}' to the address of the following instruction. Valid assemblable syntax in MASM, TASM, and NASM."
            ),
            Language::Spanish => format!(
                "Asigna el nombre simbólico '{label}' a la dirección de memoria de la instrucción siguiente. Es sintaxis ensamblable válida en MASM, TASM y NASM para bifurcaciones y saltos (JMP, JNZ, CALL)."
            ),
        };
        let node = ExplanationNode::new(text, "LABEL_DEFINITION", summary, details, 1, end);
        return Some(node.assemblable());
    }

    None
}

/// The segment register of a memory operand with an override written on one line, such as `ES:[DI]`.
fn segment_override(text: &str) -> Option<&str> {
    let segment = text
        .get(..2)
        .filter(|segment| is_any(segment, &["CS", "DS", "SS", "ES", "FS", "GS"]))?;
    let address = text[2..].strip_prefix(':')?.trim_start();
    let inside = address.strip_prefix('[')?.strip_suffix(']')?;
    let one_line = !inside.contains(['\n', '\r', '\u{0085}', '\u{2028}', '\u{2029}']);
    one_line.then_some(segment)
}

/// The name of a label definition, such as `bucle:`.
fn label_definition(text: &str) -> Option<&str> {
    let name = text.strip_suffix(':')?;
    let starts = |c: char| c.is_ascii_alphabetic() || matches!(c, '_' | '@' | '?');
    let mut characters = name.chars();
    (characters.next().is_some_and(starts) && characters.all(|c| starts(c) || c.is_ascii_digit())).then_some(name)
}

fn interrupt_call(text: &str, language: Language) -> Option<ExplanationNode> {
    let tokens = AssemblyLexer::default().tokenize(text);
    let has_int = tokens.iter().any(|token| token.text.eq_ignore_ascii_case("INT"));
    let has_21h = tokens.iter().any(|token| {
        token.text.eq_ignore_ascii_case("21h") || token.text.eq_ignore_ascii_case("0x21") || token.text == "33"
    });
    if !(has_int && has_21h) {
        return None;
    }
    let summary = language.pick(
        "DOS Services Interrupt · Operating System Dispatcher",
        "Interrupción de servicios DOS · Despachador del sistema operativo",
    );
    let details = language.pick(
        "Invokes MS-DOS system services. The specific service function is chosen in register AH (e.g., AH=09h prints a $-terminated string, AH=0Ah reads buffered keyboard input, AH=4Ch exits the program).",
        "Llama a los servicios del sistema operativo DOS. El servicio concreto a ejecutar se selecciona mediante el registro AH (por ejemplo, AH=09h imprime una cadena terminada en $, AH=0Ah lee texto del teclado en un búfer, AH=4Ch termina el programa). Los parámetros y búferes se pasan en registros (comúnmente DS:DX).",
    );
    Some(ExplanationNode::new("INT 21h", "INTERRUPT_SERVICE", summary, details, 1, 1 + utf16_len(text)).assemblable())
}

fn instruction_explanation(instruction: &InstructionNode, raw: &str, language: Language) -> ExplanationNode {
    let mnemonic = instruction.mnemonic.to_uppercase();
    let info = catalog::find(&mnemonic);
    let summary = match &info {
        Some(info) => info.summary(language),
        None => language.pick("Assembly instruction", "Instrucción ensamblador"),
    };
    let flags = if info.as_ref().is_some_and(|info| info.flags.is_any_affected()) {
        language.pick("modifies flags", "modifica banderas")
    } else {
        language.pick("preserves all flags", "no modifica banderas")
    };

    let mut children = Vec::new();
    let kind = language.pick(
        "Instruction · data transfer · 8086+ · ",
        "Instrucción · transferencia · 8086+ · ",
    );
    children.push(ExplanationNode::new(
        mnemonic.to_lowercase(),
        "INSTRUCTION",
        format!("{summary} · {flags}"),
        format!("{kind}{flags}"),
        instruction.column,
        instruction.column + utf16_len(&mnemonic),
    ));

    let operands = &instruction.parsed_operands;
    for (position, operand) in operands.iter().enumerate() {
        if position > 0 {
            children.push(ExplanationNode::new(
                ",",
                "SEPARATOR",
                language.pick("Separator dest, src", "Separador destino, origen"),
                language.pick(
                    "Operand separator; in Intel syntax the destination operand comes first",
                    "Separador de operandos; en sintaxis Intel el destino va primero",
                ),
                operand.start_column().saturating_sub(1),
                operand.start_column(),
            ));
        }
        children.push(operand_explanation(operand, language, Some(position == 0)));
    }

    // Why the addressing mode is, or would not be, valid.
    for operand in operands {
        if let ParsedOperand::Memory(memory) = operand
            && (memory.expression.base.is_some() || memory.expression.index.is_some())
        {
            children.push(ExplanationNode::new(
                language.pick("Addressing Rules", "Reglas de Direccionamiento"),
                "ADDRESSING_RULES",
                language.pick("Valid and invalid 16-bit combinations", "Combinaciones válidas e inválidas en 16 bits"),
                language.pick(
                    "Why [bx+bp] is invalid: two base registers. Why [ax] is invalid: AX cannot be a base register in 16-bit addressing. In 32-bit addressing both would be valid.",
                    "Por qué no vale [bx+bp]: dos bases. Por qué no vale [ax]: AX no puede ser base con dirección de 16 bits. Con dirección de 32 bits ambas serían válidas.",
                ),
                operand.start_column(),
                operand.end_column(),
            ));
        }
    }

    let statement = language.pick("Instruction statement · ", "Sentencia de instrucción · ");
    ExplanationNode {
        children,
        ..ExplanationNode::new(
            raw,
            "STATEMENT",
            format!("{statement}{mnemonic} ({summary})"),
            "",
            1,
            1 + utf16_len(raw),
        )
        .assemblable()
    }
}

/// `is_destination` is `None` for an operand explained on its own, which is then read as a source.
fn operand_explanation(operand: &ParsedOperand, language: Language, is_destination: Option<bool>) -> ExplanationNode {
    let is_destination = is_destination.unwrap_or(false);
    let spanish = language == Language::Spanish;
    match operand {
        ParsedOperand::Register(register) => {
            let (bits, name) = (register.bit_size, &register.register_name);
            let summary = match (spanish, is_destination) {
                (true, true) => format!("operando · registro de {bits} bits · destino · se escribe completo"),
                (true, false) => format!("operando · registro de {bits} bits · origen · se lee"),
                (false, true) => format!("operand · {bits}-bit register · destination · written complete"),
                (false, false) => format!("operand · {bits}-bit register · source · read"),
            };
            let details = match (spanish, is_destination) {
                (true, true) => {
                    format!("Registro {name} ({bits} bits). Destino de la operación: se escribe el resultado completo.")
                }
                (true, false) => {
                    format!("Registro {name} ({bits} bits). Origen de la operación: se lee su valor sin modificarlo.")
                }
                (false, _) => format!("Register {name} ({bits} bits)."),
            };
            ExplanationNode::new(
                &register.raw_text,
                "REGISTER_OPERAND",
                summary,
                details,
                register.start_column,
                register.end_column,
            )
        }
        ParsedOperand::Memory(memory) => {
            let expression = &memory.expression;
            let span = (memory.start_column, memory.end_column);
            let summary = match (spanish, is_destination) {
                (true, true) => "operando · memoria · se escribe · tamaño 16 bits (lo fija AX)",
                (true, false) => "operando · memoria · se lee · tamaño 16 bits (lo fija AX)",
                (false, true) => "operand · memory · written · 16-bit size",
                (false, false) => "operand · memory · read · 16-bit size",
            };
            let part =
                |title: &str, role, note: &str, start, end| ExplanationNode::new(title, role, note, note, start, end);

            let mut children = vec![ExplanationNode::new(
                "[ ]",
                "BRACKETS",
                language.pick("memory content dereference", "acceso al contenido de la memoria"),
                language.pick(
                    "Square brackets dereference memory content.",
                    "Los corchetes indican acceso al contenido almacenado en la memoria en esa dirección.",
                ),
                span.0,
                span.1,
            )];
            if let Some(base) = &expression.base {
                let note = if is_any(&base.text, &["BX", "BP"]) {
                    language.pick(
                        "base register (one of only two valid bases in 16-bit)",
                        "base (una de las dos únicas bases válidas con dirección de 16 bits)",
                    )
                } else {
                    language.pick("base register", "registro base")
                };
                children.push(part(
                    &base.text.to_lowercase(),
                    "BASE_REGISTER",
                    note,
                    base.start_column,
                    base.end_column,
                ));
            }
            if let Some(index) = &expression.index {
                let note = if is_any(&index.text, &["SI", "DI"]) {
                    language.pick(
                        "index register (one of only two valid indices in 16-bit)",
                        "índice (uno de los dos únicos índices válidos)",
                    )
                } else {
                    language.pick("index register", "registro índice")
                };
                children.push(part(
                    &index.text.to_lowercase(),
                    "INDEX_REGISTER",
                    note,
                    index.start_column,
                    index.end_column,
                ));
            }
            if let Some(displacement) = expression
                .displacement
                .as_ref()
                .filter(|_| expression.has_displacement())
            {
                let note = language.pick(
                    "displacement offset, assembled into the instruction",
                    "desplazamiento, sumado al ensamblar",
                );
                children.push(part(
                    displacement.text.trim(),
                    "DISPLACEMENT",
                    note,
                    displacement.start_column,
                    displacement.end_column,
                ));
            }

            let segment = memory.effective_segment();
            let segment_note = match (spanish, memory.segment_override.is_some()) {
                (true, true) => format!("segmento explícito {segment}"),
                (true, false) => "DS por omisión (sería SS si la base fuera BP)".to_owned(),
                (false, true) => format!("explicit segment {segment}"),
                (false, false) => "DS by default (would be SS if base was BP)".to_owned(),
            };
            children.push(part("segmento", "SEGMENT", &segment_note, span.0, span.1));

            let effective = expression.effective_address_formula();
            let physical = format!("{segment}×16 + efectiva ({effective})");
            let address = if spanish {
                format!("efectiva = {effective} ; física = {physical}")
            } else {
                format!("effective = {effective} ; physical = {physical}")
            };
            children.push(part("dirección", "ADDRESS_CALCULATION", &address, span.0, span.1));

            ExplanationNode {
                children,
                ..ExplanationNode::new(&memory.raw_text, "MEMORY_OPERAND", summary, summary, span.0, span.1)
                    .assemblable()
            }
        }
        ParsedOperand::Immediate(immediate) => {
            let value = immediate
                .numeric_value
                .map(|value| format!(" ({value})"))
                .unwrap_or_default();
            let summary = format!(
                "{}{value}",
                language.pick("operand · immediate constant", "operando · constante inmediata")
            );
            ExplanationNode::new(
                &immediate.raw_text,
                "IMMEDIATE_OPERAND",
                &summary,
                &summary,
                immediate.start_column,
                immediate.end_column,
            )
        }
        ParsedOperand::Symbol(symbol) => {
            let summary = format!(
                "{} '{}'",
                language.pick("operand · symbol / label", "operando · símbolo / etiqueta"),
                symbol.symbol_name
            );
            ExplanationNode::new(
                &symbol.raw_text,
                "SYMBOL_OPERAND",
                &summary,
                &summary,
                symbol.start_column,
                symbol.end_column,
            )
        }
        ParsedOperand::Unknown(unknown) => ExplanationNode::new(
            &unknown.raw_text,
            "UNKNOWN_OPERAND",
            &unknown.raw_text,
            &unknown.raw_text,
            unknown.start_column,
            unknown.end_column,
        ),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn spanish(selection: &str) -> ExplanationNode {
        explain_selection(selection, Language::Spanish, None)
            .unwrap_or_else(|| panic!("no explanation for {selection}"))
    }

    fn child<'a>(nodes: &'a [ExplanationNode], role: &str) -> &'a ExplanationNode {
        nodes
            .iter()
            .find(|node| node.role == role)
            .unwrap_or_else(|| panic!("no {role} among {nodes:?}"))
    }

    #[test]
    fn takes_apart_an_instruction_with_a_memory_operand() {
        let root = spanish("mov ax, [bx+si+4]");
        assert_eq!(root.role, "STATEMENT");

        let mnemonic = child(&root.children, "INSTRUCTION");
        assert_eq!(mnemonic.title, "mov");
        assert!(mnemonic.details.to_lowercase().contains("no modifica banderas"));

        let ax = child(&root.children, "REGISTER_OPERAND");
        assert_eq!(ax.title, "ax");
        assert!(ax.summary.contains("destino"));
        assert!(ax.summary.contains("se escribe completo"));

        let comma = child(&root.children, "SEPARATOR");
        assert_eq!(comma.title, ",");
        assert!(comma.details.contains("destino va primero"));

        let memory = child(&root.children, "MEMORY_OPERAND");
        assert_eq!(memory.title, "[bx+si+4]");
        assert!(memory.summary.contains("se lee"));
        let parts = [
            ("BRACKETS", "contenido de la memoria"),
            ("BASE_REGISTER", "base"),
            ("INDEX_REGISTER", "índice"),
            ("DISPLACEMENT", "desplazamiento"),
            ("SEGMENT", "DS por omisión"),
            ("ADDRESS_CALCULATION", "efectiva"),
            ("ADDRESS_CALCULATION", "física"),
        ];
        for (role, text) in parts {
            let part = child(&memory.children, role);
            assert!(part.summary.contains(text), "{role}: {}", part.summary);
        }

        let rules = child(&root.children, "ADDRESSING_RULES");
        for text in ["[bx+bp]", "dos bases", "[ax]", "32 bits"] {
            assert!(rules.details.contains(text), "{text} is missing from {}", rules.details);
        }
    }

    #[test]
    fn tells_the_meanings_of_a_colon_apart() {
        // DS:DX is the notation of a logical address: not code, and not a concatenation.
        let address = spanish("DS:DX");
        assert!(address.notation_not_code);
        assert!(!address.assemblable_syntax);
        assert!(address.summary.contains("Notación"));
        assert!(address.details.to_lowercase().contains("no concatenación"));
        assert!(address.details.to_lowercase().contains("no es código"));

        // DX:AX is the notation of a register pair.
        let pair = spanish("DX:AX");
        assert!(pair.notation_not_code);
        assert!(!pair.assemblable_syntax);
        assert!(pair.summary.contains("Notación"));
        assert!(pair.details.to_lowercase().contains("no representan concatenación"));

        // A label definition is assemblable syntax.
        let label = spanish("bucle:");
        assert!(!label.notation_not_code);
        assert!(label.assemblable_syntax);
        assert_eq!(label.role, "LABEL_DEFINITION");

        // So is a segment override.
        let segment_override = spanish("ES:[DI]");
        assert!(!segment_override.notation_not_code);
        assert!(segment_override.assemblable_syntax);
        assert_eq!(segment_override.role, "SEGMENT_OVERRIDE_SYNTAX");
    }

    #[test]
    fn reads_21h_after_int_as_the_dos_dispatcher_and_not_as_a_character() {
        let node = spanish("int 21h");
        assert_eq!(node.role, "INTERRUPT_SERVICE");
        assert!(node.details.contains("DOS"));
        assert!(!node.details.contains("ASCII"));
    }

    #[test]
    fn a_project_symbol_wins_and_the_instruction_of_the_same_name_becomes_a_note() {
        let mut index = ProjectSymbolIndex::default();
        index.update_file("main.asm", "LOOP MACRO\nENDM\n");
        let request = ExplainRequest {
            text: "LOOP",
            line: 1,
            column: 1,
            language: Language::Spanish,
            context: None,
            symbol_index: Some(&index),
        };

        let root = explain(&request).unwrap();

        assert_eq!(root.role, "USER_SYMBOL");
        assert_eq!(root.title, "LOOP");
        assert_eq!(root.children.first().map(|note| note.role), Some("HOMONYM_INSTRUCTION"));
    }

    #[test]
    fn an_explanation_becomes_hover_content_with_its_first_part_as_the_secondary_card() {
        let info = spanish("mov ax, bx").to_hover_info();
        assert_eq!(info.title, "mov ax, bx");
        assert_eq!(info.syntax.as_deref(), Some("[STATEMENT]"));
        assert_eq!(info.secondary.map(|secondary| secondary.title), Some("mov".to_owned()));
    }
}

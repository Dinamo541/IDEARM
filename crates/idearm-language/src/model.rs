//! The abstract syntax tree of an Assembly source file and the structured form of instruction operands.

use crate::Language;
use crate::text::with_upper;

/// A label definition, such as `entrada:`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LabelNode {
    pub name: String,
    pub line: u32,
    pub column: u32,
    pub is_local: bool,
}

/// A segment: `.CODE`, `.DATA`, `.STACK`, or `name SEGMENT ... name ENDS`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SegmentNode {
    pub name: String,
    /// `"code"`, `"data"` or `"stack"` for the simplified directives, `"segment"` for the classical form.
    pub kind: String,
    pub line: u32,
    pub column: u32,
    pub end_line: u32,
}

/// An instruction statement, such as `MOV AX, @DATA`. `.EXIT` and `.STARTUP` are recorded as instructions too,
/// because they generate code.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct InstructionNode {
    /// Upper case.
    pub mnemonic: String,
    /// The text of each operand; `parsed_operands` holds the same operands in structured form.
    pub operands: Vec<String>,
    pub line: u32,
    pub column: u32,
    pub comment: Option<String>,
    pub parsed_operands: Vec<ParsedOperand>,
}

/// An include directive, such as `INCLUDE MACROS.INC`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct IncludeNode {
    pub path: String,
    pub line: u32,
    pub column: u32,
}

/// A procedure, `main PROC ... main ENDP`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ProcedureNode {
    pub name: String,
    pub line: u32,
    pub column: u32,
    pub end_line: u32,
    pub is_far: bool,
    pub is_public: bool,
}

/// A macro definition, such as `print_str MACRO texto`.
///
/// Only the name is kept, because the rules that need it only ask whether a word is a macro of this file: a macro
/// invocation looks exactly like a mistyped instruction, and without this node every invocation would be reported.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MacroNode {
    pub name: String,
    pub line: u32,
    pub column: u32,
}

/// A constant definition, such as `BUFFER_SIZE EQU 256`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ConstantNode {
    pub name: String,
    pub value: String,
    pub line: u32,
    pub column: u32,
}

/// A data declaration, such as `mensaje DB 'Hola Mundo', '$'`. An anonymous one has an empty name.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DataNode {
    pub name: String,
    /// Upper case: `DB`, `DW`, `DD`, `DQ` or `DT`.
    pub directive: String,
    pub initial_value: String,
    pub line: u32,
    pub column: u32,
}

/// A statement whose first word the parser did not recognise, such as `MUV AX, 1`.
///
/// This node only records "the parser did not recognise this word"; deciding whether it is a mistake belongs to
/// the lint rules, because the word may still be a macro or a symbol defined elsewhere in the project.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UnknownStatementNode {
    /// The word as the user typed it.
    pub word: String,
    pub line: u32,
    pub column: u32,
    /// How many UTF-16 code units the word spans, so an editor can underline exactly it.
    pub length: u32,
}

/// A statement of a source file.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Statement {
    Label(LabelNode),
    Segment(SegmentNode),
    Instruction(InstructionNode),
    Include(IncludeNode),
    Procedure(ProcedureNode),
    Macro(MacroNode),
    Constant(ConstantNode),
    Data(DataNode),
    Unknown(UnknownStatementNode),
}

impl Statement {
    pub fn line(&self) -> u32 {
        match self {
            Statement::Label(n) => n.line,
            Statement::Segment(n) => n.line,
            Statement::Instruction(n) => n.line,
            Statement::Include(n) => n.line,
            Statement::Procedure(n) => n.line,
            Statement::Macro(n) => n.line,
            Statement::Constant(n) => n.line,
            Statement::Data(n) => n.line,
            Statement::Unknown(n) => n.line,
        }
    }

    pub fn column(&self) -> u32 {
        match self {
            Statement::Label(n) => n.column,
            Statement::Segment(n) => n.column,
            Statement::Instruction(n) => n.column,
            Statement::Include(n) => n.column,
            Statement::Procedure(n) => n.column,
            Statement::Macro(n) => n.column,
            Statement::Constant(n) => n.column,
            Statement::Data(n) => n.column,
            Statement::Unknown(n) => n.column,
        }
    }
}

/// A parsed source file: every statement in order, and the same nodes again grouped by kind for the consumers
/// that only care about one.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct SourceFileNode {
    pub statements: Vec<Statement>,
    /// Includes procedures left open at the end of the file, which are not in `statements`.
    pub procedures: Vec<ProcedureNode>,
    pub labels: Vec<LabelNode>,
    pub data_definitions: Vec<DataNode>,
    pub constants: Vec<ConstantNode>,
    pub segments: Vec<SegmentNode>,
    pub includes: Vec<IncludeNode>,
    /// The names this file declares with `EXTRN` or `EXTERN`: another file of the program defines them.
    pub externals: Vec<String>,
    pub instructions: Vec<InstructionNode>,
}

// --- Operands ---

/// What a piece of an operand is.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ComponentRole {
    SegmentOverride,
    SizePrefix,
    BracketOpen,
    BracketClose,
    BaseRegister,
    IndexRegister,
    Scale,
    Displacement,
    Operator,
    Symbol,
    Register,
    Immediate,
    Unknown,
}

/// A piece of a parsed operand and the columns it spans (the end column is exclusive).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OperandComponent {
    pub text: String,
    pub line: u32,
    pub start_column: u32,
    pub end_column: u32,
    pub role: ComponentRole,
}

/// The breakdown of a memory address, such as `[bx+si+4]` or `[eax*4+tabla]`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MemoryExpression {
    /// The text between the brackets.
    pub raw_inner: String,
    /// The columns of the brackets, or `None` for a direct address written without them (`ES:variable`).
    pub bracket_start_column: Option<u32>,
    pub bracket_end_column: Option<u32>,
    pub base: Option<OperandComponent>,
    pub index: Option<OperandComponent>,
    /// 1 when the index is not scaled.
    pub scale: i32,
    pub scale_component: Option<OperandComponent>,
    pub displacement: Option<OperandComponent>,
    pub displacement_value: Option<i64>,
    pub displacement_symbol: Option<String>,
    pub components: Vec<OperandComponent>,
}

impl MemoryExpression {
    pub fn has_scale(&self) -> bool {
        self.scale > 1
    }

    pub fn has_displacement(&self) -> bool {
        self.displacement.as_ref().is_some_and(|d| !d.text.trim().is_empty())
    }

    /// The address size in bits (16, 32 or 64) that the base or the index implies; 16 without registers.
    pub fn address_size(&self) -> u32 {
        [&self.base, &self.index]
            .into_iter()
            .flatten()
            .map(|register| general_register_bits(&register.text))
            .find(|bits| *bits > 0)
            .unwrap_or(16)
    }

    /// The segment the CPU uses when none is written: SS when the base is a stack or frame pointer, DS otherwise.
    pub fn default_segment(&self) -> &'static str {
        let stack_based = self
            .base
            .as_ref()
            .is_some_and(|base| crate::text::is_any_ignore_case(&base.text, &["BP", "EBP", "RBP", "SP", "ESP", "RSP"]));
        if stack_based { "SS" } else { "DS" }
    }

    /// The effective address as a formula, such as `BX + SI + 4`.
    pub fn effective_address_formula(&self) -> String {
        let mut formula = String::new();
        if let Some(base) = &self.base {
            formula.push_str(&base.text.to_uppercase());
        }
        if let Some(index) = &self.index {
            if !formula.is_empty() {
                formula.push_str(" + ");
            }
            formula.push_str(&index.text.to_uppercase());
            if self.scale > 1 {
                formula.push_str(&format!(" * {}", self.scale));
            }
        }
        if let Some(displacement) = self.displacement.as_ref().filter(|d| !d.text.trim().is_empty()) {
            let d = displacement.text.trim();
            let sign = d.chars().next().filter(|c| matches!(c, '+' | '-'));
            match sign {
                Some(sign) if !formula.is_empty() => formula.push_str(&format!(" {sign} {}", d[1..].trim())),
                None if !formula.is_empty() => formula.push_str(&format!(" + {d}")),
                _ => formula.push_str(d),
            }
        }
        if formula.is_empty() { "0".to_owned() } else { formula }
    }

    /// The real-mode 20-bit physical address as a formula: segment * 16 + effective address.
    pub fn physical_address_formula(&self, segment_override: Option<&str>) -> String {
        let segment = match segment_override.filter(|s| !s.trim().is_empty()) {
            Some(segment) => segment.to_uppercase(),
            None => self.default_segment().to_owned(),
        };
        format!("{segment} * 16 + ({})", self.effective_address_formula())
    }

    /// Whether this is a valid 16-bit addressing mode: only BX or BP as base, only SI or DI as index, no scale.
    pub fn is_valid_16_bit(&self) -> bool {
        self.invalid_16_bit_reason(Language::English).is_none()
    }

    /// Why this expression is not valid in 16-bit addressing, or `None` if it is.
    pub fn invalid_16_bit_reason(&self, language: Language) -> Option<String> {
        let say = |english: String, spanish: String| Some(language.pick(&english, &spanish).to_owned());
        if self.scale > 1 {
            let scale = self.scale;
            return say(
                format!("Register scaling (*{scale}) requires 32 or 64-bit addressing (80386+)"),
                format!("El escalado de registro (*{scale}) requiere direccionamiento de 32 o 64 bits (80386+)"),
            );
        }
        let registers = self.components.iter().filter(|c| {
            matches!(
                c.role,
                ComponentRole::BaseRegister | ComponentRole::IndexRegister | ComponentRole::Register
            )
        });
        for component in registers {
            let reg = component.text.to_uppercase();
            let bits = general_register_bits(&reg);
            if bits > 16 {
                return say(
                    format!("Register {reg} is {bits}-bit; requires 32/64-bit addressing"),
                    format!("El registro {reg} es de {bits} bits; requiere direccionamiento de 32/64 bits"),
                );
            }
            if !matches!(reg.as_str(), "BX" | "BP" | "SI" | "DI") {
                return say(
                    format!(
                        "{reg} cannot be used as base or index register in 16-bit addressing (only BX, BP, SI, DI)"
                    ),
                    format!(
                        "{reg} no puede ser registro base ni índice con dirección de 16 bits (sólo BX, BP, SI, DI)"
                    ),
                );
            }
        }
        let count = |names: [&str; 2]| {
            self.components
                .iter()
                .filter(|c| names.iter().any(|n| c.text.eq_ignore_ascii_case(n)))
                .count()
        };
        if count(["BX", "BP"]) > 1 {
            return say(
                "Two base registers (combining two bases is not valid in 16-bit addressing)".to_owned(),
                "Dos registros base (no es válida la combinación de dos bases en 16 bits)".to_owned(),
            );
        }
        if count(["SI", "DI"]) > 1 {
            return say(
                "Two index registers (combining two indices is not valid in 16-bit addressing)".to_owned(),
                "Dos registros índice (no es válida la combinación de dos índices en 16 bits)".to_owned(),
            );
        }
        None
    }

    /// Whether a register of 32 or 64 bits takes part in the address, which makes it a 32/64-bit address.
    pub fn uses_wide_registers(&self) -> bool {
        self.components.iter().any(|c| general_register_bits(&c.text) > 16)
    }
}

/// The width in bits of a general-purpose, segment, pointer or flags register; 0 for any other word.
pub(crate) fn general_register_bits(name: &str) -> u32 {
    with_upper(name, |upper| match upper {
        "AL" | "AH" | "BL" | "BH" | "CL" | "CH" | "DL" | "DH" | "SIL" | "DIL" | "BPL" | "SPL" => 8,
        "AX" | "BX" | "CX" | "DX" | "SI" | "DI" | "BP" | "SP" | "IP" | "FLAGS" | "CS" | "DS" | "SS" | "ES" | "FS"
        | "GS" => 16,
        "EAX" | "EBX" | "ECX" | "EDX" | "ESI" | "EDI" | "EBP" | "ESP" | "EIP" | "EFLAGS" => 32,
        "RAX" | "RBX" | "RCX" | "RDX" | "RSI" | "RDI" | "RBP" | "RSP" | "RIP" | "RFLAGS" => 64,
        _ => numbered_register_bits(upper).unwrap_or(0),
    })
}

/// The width of R8 to R15 and their `B`, `W` and `D` views.
fn numbered_register_bits(upper: &str) -> Option<u32> {
    let rest = upper.strip_prefix('R')?;
    let (number, bits) = match rest.as_bytes().last()? {
        b'B' => (&rest[..rest.len() - 1], 8),
        b'W' => (&rest[..rest.len() - 1], 16),
        b'D' => (&rest[..rest.len() - 1], 32),
        _ => (rest, 64),
    };
    matches!(number, "8" | "9" | "10" | "11" | "12" | "13" | "14" | "15").then_some(bits)
}

/// A register operand, such as `AX`, `EBX` or `CL`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RegisterOperand {
    pub raw_text: String,
    pub line: u32,
    pub start_column: u32,
    pub end_column: u32,
    /// Upper case.
    pub register_name: String,
    pub bit_size: u32,
}

/// An immediate operand, such as `4`, `10h` or `'A'`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ImmediateOperand {
    pub raw_text: String,
    pub line: u32,
    pub start_column: u32,
    pub end_column: u32,
    /// `None` for a string or a literal that does not fit 64 bits.
    pub numeric_value: Option<i64>,
    /// The smallest of 8, 16, 32 or 64 bits that holds the value; 0 when the value is not known.
    pub bit_size_hint: u32,
}

/// A memory operand, such as `[bx+si+4]`, `ES:[di]` or `word ptr [bp-2]`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MemoryOperand {
    pub raw_text: String,
    pub line: u32,
    pub start_column: u32,
    pub end_column: u32,
    /// Upper case, without the colon.
    pub segment_override: Option<String>,
    pub segment_component: Option<OperandComponent>,
    /// Upper case, such as `WORD PTR` or `BYTE`.
    pub size_prefix: Option<String>,
    pub size_component: Option<OperandComponent>,
    pub expression: MemoryExpression,
}

impl MemoryOperand {
    /// The written segment override, or the default segment of the expression.
    pub fn effective_segment(&self) -> &str {
        self.segment_override
            .as_deref()
            .unwrap_or_else(|| self.expression.default_segment())
    }
}

/// A symbol or label operand, such as `@data`, `my_var` or `buffer`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SymbolOperand {
    pub raw_text: String,
    pub line: u32,
    pub start_column: u32,
    pub end_column: u32,
    pub symbol_name: String,
}

/// An operand the parser could not classify. Keeping it, with its span, is what lets the rules stay silent about
/// constructs they do not understand instead of reporting them.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UnknownOperand {
    pub raw_text: String,
    pub line: u32,
    pub start_column: u32,
    pub end_column: u32,
}

/// The kind of a [`ParsedOperand`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ParsedOperandKind {
    Register,
    Immediate,
    Memory,
    Symbol,
    Unknown,
}

/// A structured instruction operand. The end column is exclusive.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ParsedOperand {
    Register(RegisterOperand),
    Immediate(ImmediateOperand),
    Memory(Box<MemoryOperand>),
    Symbol(SymbolOperand),
    Unknown(UnknownOperand),
}

impl ParsedOperand {
    pub fn kind(&self) -> ParsedOperandKind {
        match self {
            ParsedOperand::Register(_) => ParsedOperandKind::Register,
            ParsedOperand::Immediate(_) => ParsedOperandKind::Immediate,
            ParsedOperand::Memory(_) => ParsedOperandKind::Memory,
            ParsedOperand::Symbol(_) => ParsedOperandKind::Symbol,
            ParsedOperand::Unknown(_) => ParsedOperandKind::Unknown,
        }
    }

    pub fn raw_text(&self) -> &str {
        match self {
            ParsedOperand::Register(o) => &o.raw_text,
            ParsedOperand::Immediate(o) => &o.raw_text,
            ParsedOperand::Memory(o) => &o.raw_text,
            ParsedOperand::Symbol(o) => &o.raw_text,
            ParsedOperand::Unknown(o) => &o.raw_text,
        }
    }

    pub fn line(&self) -> u32 {
        match self {
            ParsedOperand::Register(o) => o.line,
            ParsedOperand::Immediate(o) => o.line,
            ParsedOperand::Memory(o) => o.line,
            ParsedOperand::Symbol(o) => o.line,
            ParsedOperand::Unknown(o) => o.line,
        }
    }

    pub fn start_column(&self) -> u32 {
        match self {
            ParsedOperand::Register(o) => o.start_column,
            ParsedOperand::Immediate(o) => o.start_column,
            ParsedOperand::Memory(o) => o.start_column,
            ParsedOperand::Symbol(o) => o.start_column,
            ParsedOperand::Unknown(o) => o.start_column,
        }
    }

    pub fn end_column(&self) -> u32 {
        match self {
            ParsedOperand::Register(o) => o.end_column,
            ParsedOperand::Immediate(o) => o.end_column,
            ParsedOperand::Memory(o) => o.end_column,
            ParsedOperand::Symbol(o) => o.end_column,
            ParsedOperand::Unknown(o) => o.end_column,
        }
    }
}

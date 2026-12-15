//! The x86 addressing modes at 16, 32 and 64 bits (AA-P4-03): the official combinations with their teaching
//! notes, and the check that tells a student why an address is not valid for the target CPU.

use crate::Language;
use crate::model::MemoryExpression;
use crate::text::is_any_ignore_case;

/// An addressing mode as the Academic Center presents it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct AddressingMode {
    pub id: &'static str,
    pub name_en: &'static str,
    pub name_es: &'static str,
    /// 16, 32 or 64.
    pub address_size: u32,
    pub pattern: &'static str,
    pub example: &'static str,
    pub default_segment: &'static str,
    pub description_en: &'static str,
    pub description_es: &'static str,
}

impl AddressingMode {
    /// The nine valid combinations of 16-bit addressing.
    pub const MODES_16_BIT: &'static [AddressingMode] = &[
        AddressingMode {
            id: "addr.16.bx_si",
            name_en: "Based Indexed (BX + SI)",
            name_es: "Basado con índice (BX + SI)",
            address_size: 16,
            pattern: "[BX + SI + disp]",
            example: "[bx+si+4]",
            default_segment: "DS",
            description_en: "Base register BX with index SI and optional 8/16-bit displacement. Default segment is DS.",
            description_es: "Registro base BX con índice SI y desplazamiento opcional de 8/16 bits. Segmento por omisión DS.",
        },
        AddressingMode {
            id: "addr.16.bx_di",
            name_en: "Based Indexed (BX + DI)",
            name_es: "Basado con índice (BX + DI)",
            address_size: 16,
            pattern: "[BX + DI + disp]",
            example: "[bx+di+2]",
            default_segment: "DS",
            description_en: "Base register BX with index DI and optional displacement. Default segment is DS.",
            description_es: "Registro base BX con índice DI y desplazamiento opcional. Segmento por omisión DS.",
        },
        AddressingMode {
            id: "addr.16.bp_si",
            name_en: "Based Indexed (BP + SI)",
            name_es: "Basado con índice (BP + SI)",
            address_size: 16,
            pattern: "[BP + SI + disp]",
            example: "[bp+si-4]",
            default_segment: "SS",
            description_en: "Base register BP with index SI. Default hardware segment is SS (stack segment).",
            description_es: "Registro base BP con índice SI. El segmento hardware por omisión es SS (segmento de pila).",
        },
        AddressingMode {
            id: "addr.16.bp_di",
            name_en: "Based Indexed (BP + DI)",
            name_es: "Basado con índice (BP + DI)",
            address_size: 16,
            pattern: "[BP + DI + disp]",
            example: "[bp+di+8]",
            default_segment: "SS",
            description_en: "Base register BP with index DI. Default hardware segment is SS (stack segment).",
            description_es: "Registro base BP con índice DI. El segmento hardware por omisión es SS (segmento de pila).",
        },
        AddressingMode {
            id: "addr.16.bx",
            name_en: "Based (BX)",
            name_es: "Basado (BX)",
            address_size: 16,
            pattern: "[BX + disp]",
            example: "[bx+4]",
            default_segment: "DS",
            description_en: "Base register BX alone with optional displacement. Default segment is DS.",
            description_es: "Registro base BX en solitario con desplazamiento opcional. Segmento por omisión DS.",
        },
        AddressingMode {
            id: "addr.16.bp",
            name_en: "Based (BP)",
            name_es: "Basado (BP)",
            address_size: 16,
            pattern: "[BP + disp]",
            example: "[bp-2]",
            default_segment: "SS",
            description_en: "Base register BP alone with optional displacement. Commonly used for stack frames. Default segment is SS.",
            description_es: "Registro base BP en solitario con desplazamiento opcional. Usado habitualmente para marcos de pila. Segmento SS.",
        },
        AddressingMode {
            id: "addr.16.si",
            name_en: "Indexed (SI)",
            name_es: "Indexado (SI)",
            address_size: 16,
            pattern: "[SI + disp]",
            example: "[si+10]",
            default_segment: "DS",
            description_en: "Source Index register alone with optional displacement. Default segment is DS.",
            description_es: "Registro Source Index en solitario con desplazamiento opcional. Segmento por omisión DS.",
        },
        AddressingMode {
            id: "addr.16.di",
            name_en: "Indexed (DI)",
            name_es: "Indexado (DI)",
            address_size: 16,
            pattern: "[DI + disp]",
            example: "[di]",
            default_segment: "DS",
            description_en: "Destination Index register alone with optional displacement. Default segment is DS.",
            description_es: "Registro Destination Index en solitario con desplazamiento opcional. Segmento por omisión DS.",
        },
        AddressingMode {
            id: "addr.16.disp",
            name_en: "Direct (Displacement Only)",
            name_es: "Directo (sólo desplazamiento)",
            address_size: 16,
            pattern: "[disp]",
            example: "[1234h]",
            default_segment: "DS",
            description_en: "Direct memory address with constant 16-bit offset. Default segment is DS.",
            description_es: "Dirección directa de memoria con desplazamiento constante de 16 bits. Segmento por omisión DS.",
        },
    ];

    /// The modes the 80386 and x86-64 add.
    pub const MODES_32_64_BIT: &'static [AddressingMode] = &[
        AddressingMode {
            id: "addr.32.sib",
            name_en: "Scaled Index with Base (SIB)",
            name_es: "Índice escalado con base (SIB)",
            address_size: 32,
            pattern: "[Base + Index * Scale + Disp]",
            example: "[eax + ecx*4 + 8]",
            default_segment: "DS/SS",
            description_en: "Any 32-bit GPR as base, any 32-bit GPR except ESP as index, scale 1/2/4/8, and 8/32-bit displacement.",
            description_es: "Cualquier registro de 32 bits como base, cualquiera salvo ESP como índice, escala 1/2/4/8 y desplazamiento.",
        },
        AddressingMode {
            id: "addr.32.scaled_index",
            name_en: "Scaled Index without Base",
            name_es: "Índice escalado sin base",
            address_size: 32,
            pattern: "[Index * Scale + Disp]",
            example: "[edx*8 + array]",
            default_segment: "DS",
            description_en: "Scaled index register without base register. Useful for table/array lookup.",
            description_es: "Registro de índice escalado sin registro base. Muy útil para tablas y vectores.",
        },
        AddressingMode {
            id: "addr.64.rip_relative",
            name_en: "RIP-Relative",
            name_es: "Relativo a RIP",
            address_size: 64,
            pattern: "[RIP + Disp32]",
            example: "[rip + msg]",
            default_segment: "CS/DS",
            description_en: "Position-independent code addressing relative to current Instruction Pointer.",
            description_es: "Direccionamiento independiente de la posición relativo al contador de programa actual.",
        },
    ];

    pub fn name(&self, language: Language) -> &'static str {
        language.pick(self.name_en, self.name_es)
    }

    pub fn description(&self, language: Language) -> &'static str {
        language.pick(self.description_en, self.description_es)
    }
}

/// Whether a memory expression is valid for the target CPU, with the reason in both languages when it is not.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Validation {
    pub is_valid: bool,
    pub reason_en: Option<String>,
    pub reason_es: Option<String>,
}

impl Validation {
    pub fn valid() -> Self {
        Self {
            is_valid: true,
            reason_en: None,
            reason_es: None,
        }
    }

    pub fn invalid(reason_en: impl Into<String>, reason_es: impl Into<String>) -> Self {
        Self {
            is_valid: false,
            reason_en: Some(reason_en.into()),
            reason_es: Some(reason_es.into()),
        }
    }
}

/// Validates a memory expression against a CPU level (0 = 8086, 3 = 80386, 7 = x86-64).
pub fn validate_addressing(expression: &MemoryExpression, cpu_level: u8) -> Validation {
    // 16-bit addresses follow the 8086 rules on every CPU ([ax] and [bx+bp] are invalid on an 80386 too);
    // before the 80386 every address is a 16-bit one.
    if cpu_level < 3 || !expression.uses_wide_registers() {
        return match expression.invalid_16_bit_reason(Language::English) {
            Some(reason_en) => {
                let reason_es = expression.invalid_16_bit_reason(Language::Spanish).unwrap_or_default();
                Validation::invalid(reason_en, reason_es)
            }
            None => Validation::valid(),
        };
    }

    if let Some(index) = &expression.index
        && is_any_ignore_case(&index.text, &["ESP", "SP", "RSP"])
    {
        let register = index.text.to_uppercase();
        return Validation::invalid(
            format!("Stack pointer ({register}) cannot be used as index register in SIB addressing"),
            format!("El puntero de pila ({register}) no puede utilizarse como registro índice en direccionamiento SIB"),
        );
    }
    Validation::valid()
}

//! Pedagogical diagrams (AA-P6-04) for register hierarchies, stack frames and the real-mode 20-bit address
//! translation, drawn as plain text so they read the same in a light or a dark theme and in a screen reader.
//!
//! The diagrams are teaching content in Spanish, like the rest of the Academic Assistant material.

/// The hierarchy of a general-purpose register and its sub-registers: 64-bit RAX, 32-bit EAX, 16-bit AX and
/// 8-bit AH/AL. Any member of a family selects it; a name of no family shows the accumulator.
pub fn render_register_hierarchy(register_name: &str) -> String {
    let register = register_name.trim().to_uppercase();
    let x = ['B', 'C', 'D']
        .into_iter()
        .find(|letter| register.contains(*letter))
        .unwrap_or('A');
    format!(
        "
+-------------------------------------------------------------------------------+
| R{x}X (64 bits, bits 63..0)                                                    |
+-----------------------------------------------+-------------------------------+
| Bits 63..32 (no accesibles como subregistro)  | E{x}X (32 bits, bits 31..0)     |
+-----------------------------------------------+---------------+---------------+
                                                | Bits 31..16   | {x}X (16 bits) |
                                                +---------------+-------+-------+
                                                                | {x}H   | {x}L   |
                                                                | 15..8 | 7..0  |
                                                                +-------+-------+

Reglas Arquitectónicas de Escritura:
1. Escribir en {x}L altera los bits 7..0 de {x}X/E{x}X/R{x}X sin modificar {x}H ni los bits 63..8.
2. Escribir en {x}H altera los bits 15..8 de {x}X/E{x}X/R{x}X sin modificar {x}L ni los bits 63..16.
3. Escribir en {x}X altera los bits 15..0 de E{x}X/R{x}X sin modificar los bits 63..16.
4. Escribir en E{x}X (en modo de 64 bits) pone automáticamente a CERO los 32 bits superiores (63..32) de R{x}X.
"
    )
    .trim()
    .to_owned()
}

/// A stack frame, with the stack growing from high to low memory, and the standard prologue and epilogue.
pub fn render_stack_frame(is_32_bit: bool) -> String {
    let diagram = if is_32_bit {
        "
Dirección Alta (+Memoria)
+------------------------------------------+
| Argumento 2: [EBP + 12]                  |
+------------------------------------------+
| Argumento 1: [EBP + 8]                   |
+------------------------------------------+
| Dirección de Retorno (EIP): [EBP + 4]    | <- Empujada automáticamente por CALL
+------------------------------------------+
| EBP Guardado del Invocador: [EBP]        | <- Apuntado por EBP tras 'mov ebp, esp'
+------------------------------------------+
| Variable Local 1: [EBP - 4]              | <- Reservada con 'sub esp, 8'
+------------------------------------------+
| Variable Local 2: [EBP - 8]              |
+------------------------------------------+
| Registros Preservados (EBX, ESI, EDI)    | <- [ESP] Cima actual de la pila
+------------------------------------------+
Dirección Baja (-Memoria, Crecimiento hacia abajo)

Secuencia Estándar de Prólogo y Epílogo:
Prólogo:
    push ebp             ; Guarda el marco anterior
    mov  ebp, esp        ; Establece el nuevo marco base
    sub  esp, 8          ; Reserva espacio para 2 variables locales (8 bytes)
Epílogo:
    mov  esp, ebp        ; Desasigna variables locales
    pop  ebp             ; Restaura el marco anterior
    ret  8               ; Retorna y libera los 8 bytes de argumentos (convención stdcall)
"
    } else {
        "
Dirección Alta (+Memoria)
+------------------------------------------+
| Argumento 2: [BP + 6]                    |
+------------------------------------------+
| Argumento 1: [BP + 4]                    |
+------------------------------------------+
| Dirección de Retorno (IP): [BP + 2]      | <- Empujada automáticamente por CALL
+------------------------------------------+
| BP Guardado del Invocador: [BP]          | <- Apuntado por BP tras 'mov bp, sp'
+------------------------------------------+
| Variable Local 1: [BP - 2]               | <- Reservada con 'sub sp, 4'
+------------------------------------------+
| Variable Local 2: [BP - 4]               |
+------------------------------------------+
| Registros Preservados (BX, SI, DI)       | <- [SP] Cima actual de la pila
+------------------------------------------+
Dirección Baja (-Memoria, Crecimiento hacia abajo)

Secuencia Estándar en Modo Real de 16 Bits:
Prólogo:
    push bp              ; Guarda el marco anterior
    mov  bp, sp          ; Establece el nuevo marco base
    sub  sp, 4           ; Reserva espacio para variables locales (4 bytes)
Epílogo:
    mov  sp, bp          ; Desasigna variables locales
    pop  bp              ; Restaura el marco anterior
    ret  4               ; Retorna y libera los 4 bytes de argumentos
"
    };
    diagram.trim().to_owned()
}

/// The 20-bit physical address of a real-mode `segment:offset` pair, worked out step by step:
/// segment * 16 + offset.
pub fn render_segmentation_20_bit(segment: u32, offset: u32) -> String {
    let shifted = (segment & 0xFFFF) << 4;
    let physical = shifted + (offset & 0xFFFF);
    let (alias_segment, alias_offset) = (physical >> 4, physical & 0xF);
    format!(
        "
Cálculo de Dirección Física en Modo Real (8086): {segment:04X}h:{offset:04X}h

  Segmento ({segment:04X}h) * 16:      {shifted:05X}h   (Desplazado 4 bits a la izquierda)
+ Desplazamiento (Offset):  +  {offset:04X}h
-------------------------------------
= Dirección Física de 20b:    {physical:05X}h   (Rango direccionable: 00000h a FFFFFh, 1 MB)

Nota de Solapamiento de Segmentos:
Múltiples combinaciones Segmento:Desplazamiento pueden mapear a la misma dirección física.
Por ejemplo, {segment:04X}h:{offset:04X}h y {alias_segment:04X}h:{alias_offset:04X}h apuntan a ubicaciones físicas calculables con la misma fórmula.
"
    )
    .trim()
    .to_owned()
}

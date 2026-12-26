//! The outline of a document: its segments, its procedures with the labels inside them, and the labels outside.

use idearm_language::model::LabelNode;
use idearm_language::parser::AssemblyParser;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum OutlineKind {
    Segment,
    Procedure,
    Label,
}

/// A node of the outline tree.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OutlineItem {
    pub name: String,
    pub kind: OutlineKind,
    pub line: u32,
    pub column: u32,
    /// The last line of the symbol: the `ENDP` of a procedure and the `ENDS` of a classical segment. A
    /// simplified segment such as `.CODE` and a label end on their own line.
    pub end_line: u32,
    pub children: Vec<OutlineItem>,
}

/// Builds the outline of a source, ordered by line.
pub fn outline(source_text: &str) -> Vec<OutlineItem> {
    if source_text.trim().is_empty() {
        return Vec::new();
    }
    let ast = AssemblyParser::default().parse(source_text);
    let item = |name: &str, kind, line, column, end_line, children| OutlineItem {
        name: name.to_owned(),
        kind,
        line,
        column,
        end_line,
        children,
    };
    let label = |label: &LabelNode| {
        item(
            &label.name,
            OutlineKind::Label,
            label.line,
            label.column,
            label.line,
            Vec::new(),
        )
    };

    let mut items: Vec<OutlineItem> = ast
        .segments
        .iter()
        .map(|segment| {
            item(
                &segment.name,
                OutlineKind::Segment,
                segment.line,
                segment.column,
                segment.end_line,
                Vec::new(),
            )
        })
        .collect();

    // A label belongs to the first procedure whose lines hold it.
    let mut remaining: Vec<&LabelNode> = ast.labels.iter().collect();
    for procedure in &ast.procedures {
        let inside = |label: &LabelNode| label.line >= procedure.line && label.line <= procedure.end_line;
        let children = remaining
            .iter()
            .filter(|label| inside(label))
            .map(|found| label(found))
            .collect();
        remaining.retain(|label| !inside(label));
        items.push(item(
            &procedure.name,
            OutlineKind::Procedure,
            procedure.line,
            procedure.column,
            procedure.end_line,
            children,
        ));
    }
    items.extend(remaining.into_iter().map(label));

    items.sort_by_key(|item| item.line);
    items
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn nests_the_labels_of_a_procedure_inside_it() {
        let code = "\
.code
main proc
step1:
    nop
step2:
    nop
main endp
";
        let items = outline(code);
        let main = items
            .iter()
            .find(|item| item.name == "main")
            .expect("main is in the outline");
        assert_eq!(main.kind, OutlineKind::Procedure);
        let children: Vec<&str> = main.children.iter().map(|child| child.name.as_str()).collect();
        assert_eq!(children, ["step1", "step2"]);
    }

    #[test]
    fn a_procedure_ends_at_its_endp_and_a_classical_segment_at_its_ends() {
        let code = "\
.data
cseg segment
main proc
step:
    nop
main endp
cseg ends
end main
";
        let ends = |name: &str| {
            let items = outline(code);
            let found = items.iter().find(|item| item.name == name).expect(name);
            (found.line, found.end_line)
        };
        assert_eq!(ends("main"), (3, 6));
        assert_eq!(ends("cseg"), (2, 7));
        // A simplified segment only knows where it starts; the next segment ends it.
        assert_eq!(ends("DATA"), (1, 1));
        let items = outline(code);
        let step = &items.iter().find(|item| item.name == "main").unwrap().children[0];
        assert_eq!((step.line, step.end_line), (4, 4));
    }

    #[test]
    fn a_procedure_without_endp_ends_at_the_last_line() {
        let ends = |code: &str| {
            let items = outline(code);
            let main = items
                .iter()
                .find(|item| item.name == "main")
                .expect("main is in the outline");
            (main.line, main.end_line)
        };
        assert_eq!(ends(".code\nmain proc\n    nop\n    ret"), (2, 4));
        // After a final line break the last line is the empty one, as an editor counts it.
        assert_eq!(ends(".code\nmain proc\n    nop\n    ret\n"), (2, 5));
    }

    #[test]
    fn a_blank_source_has_no_outline() {
        assert_eq!(outline(" \n"), []);
    }
}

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
    pub children: Vec<OutlineItem>,
}

/// Builds the outline of a source, ordered by line.
pub fn outline(source_text: &str) -> Vec<OutlineItem> {
    if source_text.trim().is_empty() {
        return Vec::new();
    }
    let ast = AssemblyParser::default().parse(source_text);
    let item = |name: &str, kind, line, column, children| OutlineItem { name: name.to_owned(), kind, line, column, children };
    let label = |label: &LabelNode| item(&label.name, OutlineKind::Label, label.line, label.column, Vec::new());

    let mut items: Vec<OutlineItem> = ast
        .segments
        .iter()
        .map(|segment| item(&segment.name, OutlineKind::Segment, segment.line, segment.column, Vec::new()))
        .collect();

    // A label belongs to the first procedure whose lines hold it.
    let mut remaining: Vec<&LabelNode> = ast.labels.iter().collect();
    for procedure in &ast.procedures {
        let inside = |label: &LabelNode| label.line >= procedure.line && label.line <= procedure.end_line;
        let children = remaining.iter().filter(|label| inside(label)).map(|found| label(found)).collect();
        remaining.retain(|label| !inside(label));
        items.push(item(&procedure.name, OutlineKind::Procedure, procedure.line, procedure.column, children));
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
        let main = items.iter().find(|item| item.name == "main").expect("main is in the outline");
        assert_eq!(main.kind, OutlineKind::Procedure);
        let children: Vec<&str> = main.children.iter().map(|child| child.name.as_str()).collect();
        assert_eq!(children, ["step1", "step2"]);
    }

    #[test]
    fn a_blank_source_has_no_outline() {
        assert_eq!(outline(" \n"), []);
    }
}

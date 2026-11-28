//! The sources of the corpus: how an entry cites one, and the reference works behind the citations.
//!
//! The corpus cites in two ways. A structured citation is `src.<work>#<section>:<page>`, the schema of annex G
//! (`docs/academic-assistant/annex-g-sources.md`, §G.4): the section and the printed page are optional, and what
//! follows the colon is a page only when it is a number (`src.intel-sdm.093#vol2:MOV` names an instruction). Any
//! other citation is free text, shown as its author wrote it.
//!
//! The corpus ships no bibliography file, so the bibliographic data of a work (author, title, edition, pages)
//! comes from annex G alone and is copied here word for word; a test compares every field with the annex. A
//! work the annex does not describe is listed with what the corpus says about it: the text of its citations.

use std::collections::BTreeMap;

use super::corpus::Corpus;

/// One citation of an entry, split into its parts.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Citation<'a> {
    /// The citation as the corpus writes it.
    pub text: &'a str,
    /// The `src.<work>` identifier of a structured citation.
    pub source_id: Option<&'a str>,
    pub section: Option<&'a str>,
    /// The printed page, when the citation gives a number.
    pub page: Option<&'a str>,
    /// What the citation names inside the section when it is not a page, such as a mnemonic.
    pub detail: Option<&'a str>,
}

impl<'a> Citation<'a> {
    pub fn parse(text: &'a str) -> Self {
        let text = text.trim();
        let mut citation = Citation { text, source_id: None, section: None, page: None, detail: None };
        if !text.starts_with("src.") {
            return citation;
        }
        let (id, locator) = text.split_once('#').unwrap_or((text, ""));
        citation.source_id = Some(id);
        let (section, rest) = locator.split_once(':').unwrap_or((locator, ""));
        citation.section = Some(section).filter(|section| !section.is_empty());
        if !rest.is_empty() && rest.bytes().all(|byte| byte.is_ascii_digit()) {
            citation.page = Some(rest);
        } else {
            citation.detail = Some(rest).filter(|rest| !rest.is_empty());
        }
        citation
    }

    /// What groups the citations of one work: the identifier of a structured citation, or the free text up to
    /// its section mark or its first colon.
    pub fn work_key(&self) -> &'a str {
        if let Some(id) = self.source_id {
            return id;
        }
        let cut = self.text.find(" §").or_else(|| self.text.find(": ")).unwrap_or(self.text.len());
        self.text[..cut].trim()
    }

    /// The reference work of annex G this citation belongs to, when its identifier names one.
    pub fn work(&self) -> Option<&'static AnnexWork> {
        let id = self.source_id?;
        ANNEX_WORKS.iter().find(|work| work.source_id == Some(id))
    }
}

/// What annex G (§G.5) says about how far a source was consulted.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SourceStatus {
    /// Consulted and verified.
    Consulted,
    /// Consulted with a declared reservation: useful, not authoritative.
    Reserved,
    /// Located, not read.
    Located,
    /// To be located.
    Pending,
    /// Unreadable in the session of the annex.
    Unreadable,
}

impl SourceStatus {
    /// A stable name of the status, for a front end to title it.
    pub fn id(self) -> &'static str {
        match self {
            Self::Consulted => "consulted",
            Self::Reserved => "reserved",
            Self::Located => "located",
            Self::Pending => "pending",
            Self::Unreadable => "unreadable",
        }
    }
}

/// A reference work as annex G records it. Every text is the annex's own; an empty one is a datum the annex
/// does not give.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct AnnexWork {
    /// The section of the annex that describes the work, such as `G.2.1`.
    pub annex_section: &'static str,
    /// The `src.<work>` identifier the corpus cites the work by, when it cites it that way.
    pub source_id: Option<&'static str>,
    pub author: &'static str,
    pub title: &'static str,
    /// The title of the original work, for a translation.
    pub original_title: &'static str,
    pub edition: &'static str,
    /// The extent of the copy and how its pages map to the printed ones.
    pub pages: &'static str,
    pub url: &'static str,
    pub revision: &'static str,
    pub status: SourceStatus,
}

/// A web source of §G.3 that annex G only names.
const NAMED: AnnexWork = AnnexWork {
    annex_section: "G.3",
    source_id: None,
    author: "",
    title: "",
    original_title: "",
    edition: "",
    pages: "",
    url: "",
    revision: "",
    status: SourceStatus::Pending,
};

/// The reference works of annex G, in its order: the local books of §G.2 and the web sources of §G.3.
///
/// `src.irvine.5e-es` is the identifier the annex itself gives (§G.4). The other three identifiers are matched
/// to the work whose edition or revision they spell: `7e-es`, `093` and `3.02`.
pub const ANNEX_WORKS: &[AnnexWork] = &[
    AnnexWork {
        annex_section: "G.2.1",
        source_id: Some("src.irvine.5e-es"),
        author: "Kip R. Irvine",
        title: "Lenguaje ensamblador para computadoras basadas en Intel",
        original_title: "Assembly Language for Intel-Based Computers",
        edition: "5th ed.",
        pages: "756 PDF pages; PDF page = printed page + 32",
        status: SourceStatus::Consulted,
        ..NAMED
    },
    AnnexWork {
        annex_section: "G.2.2",
        source_id: Some("src.stallings.7e-es"),
        author: "William Stallings",
        title: "Organización y arquitectura de computadores",
        original_title: "Computer Organization and Architecture",
        edition: "7th ed.",
        pages: "838 pages; PDF = printed + 22",
        status: SourceStatus::Consulted,
        ..NAMED
    },
    AnnexWork {
        annex_section: "G.2.3",
        author: "M. Morris Mano",
        title: "Diseño digital",
        original_title: "Digital Design",
        edition: "3rd ed.",
        pages: "535 pages",
        status: SourceStatus::Consulted,
        ..NAMED
    },
    AnnexWork {
        annex_section: "G.2.5",
        author: "Peter Abel",
        title: "Lenguaje ensamblador y programación para IBM PC y compatibles",
        original_title: "IBM PC Assembly Language and Programming",
        edition: "3rd ed.",
        pages: "283 pages",
        status: SourceStatus::Unreadable,
        ..NAMED
    },
    AnnexWork {
        source_id: Some("src.intel-sdm.093"),
        title: "Intel SDM",
        url: "intel.com/content/www/us/en/developer/articles/technical/intel-sdm.html",
        revision: "document 767375, revision 093",
        status: SourceStatus::Consulted,
        ..NAMED
    },
    AnnexWork {
        title: "Unofficial HTML rendering of the SDM",
        url: "felixcloutier.com/x86",
        status: SourceStatus::Reserved,
        ..NAMED
    },
    AnnexWork {
        source_id: Some("src.nasm.3.02"),
        title: "NASM manual",
        url: "nasm.us/doc/nasmdoc2.html",
        revision: "NASM 3.02",
        status: SourceStatus::Consulted,
        ..NAMED
    },
    AnnexWork {
        title: "GNU as, i386 variations",
        url: "sourceware.org/binutils/docs/as/i386_002dVariations.html",
        status: SourceStatus::Consulted,
        ..NAMED
    },
    AnnexWork {
        title: "Microsoft x64 ABI",
        url: "learn.microsoft.com/en-us/cpp/build/x64-calling-convention",
        revision: "ms.date 2025-03-19, updated 2026-05-21",
        status: SourceStatus::Consulted,
        ..NAMED
    },
    AnnexWork {
        title: "System V AMD64 psABI",
        url: "gitlab.com/x86-psABIs/x86-64-ABI",
        status: SourceStatus::Located,
        ..NAMED
    },
    AnnexWork { title: "Linux kernel documentation", url: "docs.kernel.org", status: SourceStatus::Located, ..NAMED },
    AnnexWork { title: "AMD manuals", ..NAMED },
    AnnexWork { title: "MASM 6.11 and TASM 3.2/4.1 manuals", ..NAMED },
    AnnexWork { title: "IBM BIOS and MS-DOS references; specialized interrupt lists", ..NAMED },
];

/// A reference work with the citations the corpus makes of it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ReferenceWork {
    /// What identifies the work in the list: its `src.` identifier, its annex title or the text it is cited by.
    pub key: String,
    /// The record of annex G, when the annex describes the work.
    pub annex: Option<&'static AnnexWork>,
    /// The distinct citations of the corpus that belong to the work, in alphabetical order.
    pub citations: Vec<String>,
    /// How many times entries of the corpus cite the work.
    pub citation_count: usize,
}

/// Every citation of the corpus, entry by entry and with repeats.
pub fn corpus_citations(corpus: &Corpus) -> Vec<&str> {
    let mut all: Vec<&String> = Vec::new();
    for instruction in corpus.instructions() {
        all.extend(&instruction.sources);
        for form in &instruction.forms {
            // A form that cites nothing of its own repeats the citations of its instruction.
            if form.sources != instruction.sources {
                all.extend(&form.sources);
            }
        }
    }
    corpus.registers().iter().for_each(|register| all.extend(&register.sources));
    corpus.syntax_items().iter().for_each(|item| all.extend(&item.sources));
    corpus.services().iter().for_each(|service| all.extend(&service.sources));
    corpus.concepts().iter().for_each(|concept| all.extend(&concept.sources));
    corpus.learning_paths().iter().for_each(|path| all.extend(&path.sources));
    all.into_iter().map(|citation| citation.trim()).filter(|citation| !citation.is_empty()).collect()
}

/// The reference works of the product: those of annex G in the annex's order, then the works only the corpus
/// names, in alphabetical order.
pub fn reference_works(corpus: &Corpus) -> Vec<ReferenceWork> {
    let mut cited: BTreeMap<&str, (BTreeMap<&str, ()>, usize)> = BTreeMap::new();
    for text in corpus_citations(corpus) {
        let group = cited.entry(Citation::parse(text).work_key()).or_default();
        group.0.insert(text, ());
        group.1 += 1;
    }
    let mut take = |key: &str| {
        let (citations, citation_count) = cited.remove(key).unwrap_or_default();
        (citations.into_keys().map(str::to_owned).collect::<Vec<_>>(), citation_count)
    };

    let mut works: Vec<ReferenceWork> = ANNEX_WORKS
        .iter()
        .map(|annex| {
            let (citations, citation_count) = annex.source_id.map(&mut take).unwrap_or_default();
            let key = annex.source_id.unwrap_or(annex.title).to_owned();
            ReferenceWork { key, annex: Some(annex), citations, citation_count }
        })
        .collect();
    works.extend(cited.into_iter().map(|(key, (citations, citation_count))| ReferenceWork {
        key: key.to_owned(),
        annex: None,
        citations: citations.into_keys().map(str::to_owned).collect(),
        citation_count,
    }));
    works
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::knowledge::embedded_resources;

    /// Annex G without the Markdown marks that surround a title, a revision or a link.
    fn annex() -> String {
        include_str!("../../../../../docs/academic-assistant/annex-g-sources.md").replace(['*', '`'], "")
    }

    #[test]
    fn a_structured_citation_gives_its_work_section_and_printed_page() {
        let citation = Citation::parse("src.irvine.5e-es#7.4.2:205");

        assert_eq!(citation.source_id, Some("src.irvine.5e-es"));
        assert_eq!((citation.section, citation.page, citation.detail), (Some("7.4.2"), Some("205"), None));
        assert_eq!(citation.work().map(|work| work.author), Some("Kip R. Irvine"));
    }

    #[test]
    fn what_follows_the_colon_is_a_page_only_when_it_is_a_number() {
        let named = Citation::parse("src.intel-sdm.093#vol2:MOV");
        assert_eq!((named.section, named.page, named.detail), (Some("vol2"), None, Some("MOV")));

        let section_only = Citation::parse("src.nasm.3.02#3.2.2");
        assert_eq!((section_only.section, section_only.page, section_only.detail), (Some("3.2.2"), None, None));

        let bare = Citation::parse("src.research.dos0ah");
        assert_eq!((bare.source_id, bare.section, bare.page), (Some("src.research.dos0ah"), None, None));
        assert_eq!(bare.work(), None, "the annex has no record of this work");
    }

    #[test]
    fn a_free_text_citation_is_kept_whole_and_grouped_by_its_work() {
        let citation = Citation::parse("Mano Digital Design §1.2: Binary Numbers");

        assert_eq!(citation.text, "Mano Digital Design §1.2: Binary Numbers");
        assert_eq!((citation.source_id, citation.section, citation.page), (None, None, None));
        assert_eq!(citation.work_key(), "Mano Digital Design");
        assert_eq!(citation.work(), None, "a citation that states no edition is not given the annex's");
        assert_eq!(Citation::parse("Intel SDM Vol. 2A: MOV and LEA").work_key(), "Intel SDM Vol. 2A");
        assert_eq!(Citation::parse("TASM 4.1 User's Guide").work_key(), "TASM 4.1 User's Guide");
    }

    #[test]
    fn every_datum_of_an_annex_work_is_written_in_annex_g() {
        let annex = annex();
        for work in ANNEX_WORKS {
            let data = [
                work.annex_section,
                work.author,
                work.title,
                work.original_title,
                work.edition,
                work.url,
                work.revision,
            ];
            for datum in data.into_iter().chain(work.pages.split("; ")).filter(|datum| !datum.is_empty()) {
                assert!(annex.contains(datum), "annex G does not say '{datum}' ({})", work.title);
            }
        }
    }

    #[test]
    fn every_reference_work_comes_from_annex_g_or_from_a_citation_of_the_corpus() {
        let corpus = Corpus::get();
        let raw: String = embedded_resources().iter().map(|(_, content)| *content).collect();
        let works = reference_works(corpus);

        assert!(works.len() > ANNEX_WORKS.len(), "the corpus cites works the annex does not describe");
        for work in &works {
            match work.annex {
                Some(annex) => assert!(ANNEX_WORKS.contains(annex)),
                None => assert!(!work.citations.is_empty(), "{} is in neither the annex nor the corpus", work.key),
            }
            assert!(work.citation_count >= work.citations.len(), "{}", work.key);
            for citation in &work.citations {
                let written = serde_json::to_string(citation).unwrap();
                assert!(raw.contains(&written), "the corpus does not cite {written}");
                assert_eq!(Citation::parse(citation).work_key(), work.key);
            }
        }
    }

    #[test]
    fn every_citation_of_the_corpus_belongs_to_one_listed_work() {
        let corpus = Corpus::get();
        let works = reference_works(corpus);
        let citations = corpus_citations(corpus);

        assert!(citations.len() > 400, "{}", citations.len());
        assert_eq!(works.iter().map(|work| work.citation_count).sum::<usize>(), citations.len());
        for citation in citations {
            let owners = works.iter().filter(|work| work.citations.iter().any(|own| own == citation)).count();
            assert_eq!(owners, 1, "{citation}");
        }
    }

    #[test]
    fn the_works_the_corpus_cites_by_identifier_carry_the_annex_record() {
        let works = reference_works(Corpus::get());
        let irvine = works.iter().find(|work| work.key == "src.irvine.5e-es").expect("Irvine");

        assert_eq!(irvine.annex.map(|annex| annex.edition), Some("5th ed."));
        assert!(irvine.citations.iter().any(|citation| citation == "src.irvine.5e-es#7.4.2:205"));
        let unknown = works.iter().find(|work| work.key == "src.undocumented-pc").expect("a work without a record");
        assert_eq!(unknown.annex, None);
    }
}

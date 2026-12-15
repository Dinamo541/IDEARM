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
//!
//! Annex G links one identifier to a work, `src.irvine.5e-es` (§G.4). Every other link between an identifier of
//! the corpus and a work of the annex is an inference of this file, marked as such so the UI can say it.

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
        let mut citation = Citation {
            text,
            source_id: None,
            section: None,
            page: None,
            detail: None,
        };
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

    /// What groups the citations of one work: the key of the annex work the citation belongs to, the identifier
    /// of any other structured citation, or the free text up to its section mark or its first colon.
    pub fn work_key(&self) -> &'a str {
        if let Some(work) = self.work() {
            return work.key();
        }
        if let Some(id) = self.source_id {
            return id;
        }
        let cut = self
            .text
            .find(" §")
            .or_else(|| self.text.find(": "))
            .unwrap_or(self.text.len());
        self.text[..cut].trim()
    }

    /// The reference work of annex G this citation belongs to: the one with its identifier, and with its section
    /// when the annex describes one part of a work apart from the rest.
    pub fn work(&self) -> Option<&'static AnnexWork> {
        let id = self.source_id?;
        ANNEX_WORKS.iter().find(|work| {
            work.source_id == Some(id) && (work.cited_section.is_empty() || self.section == Some(work.cited_section))
        })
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
    /// Available but outside the assignment: not consulted.
    Outside,
}

impl SourceStatus {
    pub const ALL: &'static [SourceStatus] = &[
        Self::Consulted,
        Self::Reserved,
        Self::Located,
        Self::Pending,
        Self::Unreadable,
        Self::Outside,
    ];

    /// A stable name of the status, for a front end to title it.
    pub fn id(self) -> &'static str {
        match self {
            Self::Consulted => "consulted",
            Self::Reserved => "reserved",
            Self::Located => "located",
            Self::Pending => "pending",
            Self::Unreadable => "unreadable",
            Self::Outside => "outside",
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
    /// The section of the citations that belong to this record, when the annex describes one part of a work
    /// apart: `vol2` for the volume 2 of the Intel manual. Empty for the whole work.
    pub cited_section: &'static str,
    /// Whether the link between `source_id` and this work is an inference of this file. False only for the
    /// identifier annex G itself gives.
    pub inferred: bool,
    pub author: &'static str,
    pub title: &'static str,
    /// The title of the original work, for a translation.
    pub original_title: &'static str,
    pub edition: &'static str,
    /// The extent of the copy and how its pages map to the printed ones.
    pub pages: &'static str,
    pub url: &'static str,
    pub revision: &'static str,
    /// What the annex says apart about this record, such as which copy it is.
    pub note: &'static str,
    pub status: SourceStatus,
}

impl AnnexWork {
    /// What identifies the record in the list of works.
    pub fn key(&self) -> &'static str {
        match (self.source_id, self.cited_section) {
            (Some("src.intel-sdm.093"), "vol2") => "src.intel-sdm.093#vol2",
            (Some(id), _) => id,
            (None, _) if self.note.is_empty() => self.title,
            (None, _) => self.note,
        }
    }
}

/// A web source of §G.3 that annex G only names.
const NAMED: AnnexWork = AnnexWork {
    annex_section: "G.3",
    source_id: None,
    cited_section: "",
    inferred: false,
    author: "",
    title: "",
    original_title: "",
    edition: "",
    pages: "",
    url: "",
    revision: "",
    note: "",
    status: SourceStatus::Pending,
};

/// The reference works of annex G, in its order: every book of §G.2 and every row of the table of §G.3. The
/// status of each is the one §G.5 gives it.
///
/// `src.irvine.5e-es` is the identifier the annex itself gives (§G.4). The annex names no other identifier, so
/// the three other links are inferred from what the identifier spells (`7e-es`, `3.02`, `093` with `vol2`) and
/// carry `inferred`. The Intel manual has two rows in the annex: its official page, consulted for the revision
/// and the list of volumes, and the volume 2 PDF, not consulted. The corpus cites the volume 2 as
/// `src.intel-sdm.093#vol2`, so those citations go to the row of the PDF and never to the consulted page; the
/// citations of the volumes 1 and 3A have no row in the annex and stay with the works only the corpus names.
pub const ANNEX_WORKS: &[AnnexWork] = &[
    AnnexWork {
        annex_section: "G.2.1",
        source_id: Some("src.irvine.5e-es"),
        author: "Kip R. Irvine",
        title: "Lenguaje ensamblador para computadoras basadas en Intel",
        original_title: "Assembly Language for Intel-Based Computers",
        edition: "5th ed.",
        pages: "756 PDF pages; body offset: PDF page = printed page + 32",
        status: SourceStatus::Consulted,
        ..NAMED
    },
    AnnexWork {
        annex_section: "G.2.2",
        source_id: Some("src.stallings.7e-es"),
        inferred: true,
        author: "William Stallings",
        title: "Organización y arquitectura de computadores",
        original_title: "Computer Organization and Architecture",
        edition: "7th ed.",
        pages: "838 pages; offset: PDF = printed + 22",
        status: SourceStatus::Consulted,
        ..NAMED
    },
    AnnexWork {
        annex_section: "G.2.3",
        author: "M. Morris Mano",
        title: "Diseño digital",
        original_title: "Digital Design",
        edition: "3rd ed.",
        pages: "535 pages; the offset varies by section",
        status: SourceStatus::Consulted,
        ..NAMED
    },
    AnnexWork {
        annex_section: "G.2.4",
        author: "M. Morris Mano",
        title: "Diseño digital",
        pages: "535 pages",
        note: "copy with the excluded topics highlighted",
        status: SourceStatus::Unreadable,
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
        annex_section: "G.2.6",
        author: "Patterson and Hennessy",
        title: "COMPUTER_ORGANIZATION_AND_DESIGN_THE_HAR.pdf",
        status: SourceStatus::Outside,
        ..NAMED
    },
    AnnexWork {
        annex_section: "G.2.6",
        title: "Compuertas Lógicas.pdf",
        status: SourceStatus::Outside,
        ..NAMED
    },
    AnnexWork {
        title: "Intel SDM (official page)",
        url: "intel.com/content/www/us/en/developer/articles/technical/intel-sdm.html",
        revision: "document 767375, revision 093",
        status: SourceStatus::Consulted,
        ..NAMED
    },
    AnnexWork {
        source_id: Some("src.intel-sdm.093"),
        cited_section: "vol2",
        inferred: true,
        title: "Intel SDM, volume 2 (PDF)",
        ..NAMED
    },
    AnnexWork {
        title: "Unofficial HTML rendering of the SDM",
        url: "felixcloutier.com/x86/{bt, sal:sar:shl:shr, iret:iretd:iretq, imul}",
        status: SourceStatus::Reserved,
        ..NAMED
    },
    AnnexWork {
        source_id: Some("src.nasm.3.02"),
        inferred: true,
        title: "NASM manual",
        url: "nasm.us/doc/nasmdoc2.html, nasmdoc3.html",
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
    AnnexWork {
        title: "Linux kernel documentation",
        url: "docs.kernel.org",
        status: SourceStatus::Located,
        ..NAMED
    },
    AnnexWork {
        title: "AMD manuals",
        ..NAMED
    },
    AnnexWork {
        title: "MASM 6.11 and TASM 3.2/4.1 manuals",
        ..NAMED
    },
    AnnexWork {
        title: "IBM BIOS and MS-DOS references; specialized interrupt lists",
        ..NAMED
    },
];

/// A reference work with the citations the corpus makes of it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ReferenceWork {
    /// What identifies the work in the list: the key of its annex record, the `src.` identifier or the text the
    /// corpus cites it by.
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
    corpus
        .registers()
        .iter()
        .for_each(|register| all.extend(&register.sources));
    corpus.syntax_items().iter().for_each(|item| all.extend(&item.sources));
    corpus
        .services()
        .iter()
        .for_each(|service| all.extend(&service.sources));
    corpus
        .concepts()
        .iter()
        .for_each(|concept| all.extend(&concept.sources));
    corpus
        .learning_paths()
        .iter()
        .for_each(|path| all.extend(&path.sources));
    all.into_iter()
        .map(|citation| citation.trim())
        .filter(|citation| !citation.is_empty())
        .collect()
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

    let mut works: Vec<ReferenceWork> = ANNEX_WORKS
        .iter()
        .map(|annex| {
            let (citations, citation_count) = cited.remove(annex.key()).unwrap_or_default();
            ReferenceWork {
                key: annex.key().to_owned(),
                annex: Some(annex),
                citations: citations.into_keys().map(str::to_owned).collect(),
                citation_count,
            }
        })
        .collect();
    works.extend(
        cited
            .into_iter()
            .map(|(key, (citations, citation_count))| ReferenceWork {
                key: key.to_owned(),
                annex: None,
                citations: citations.into_keys().map(str::to_owned).collect(),
                citation_count,
            }),
    );
    works
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeSet;

    use super::*;
    use crate::knowledge::embedded_resources;

    /// Annex G without the Markdown marks that surround a title, a revision or a link.
    fn annex() -> String {
        include_str!("../../../../../docs/academic-assistant/annex-g-sources.md").replace(['*', '`'], "")
    }

    fn work(title: &str) -> &'static AnnexWork {
        ANNEX_WORKS
            .iter()
            .find(|work| work.title == title && work.note.is_empty())
            .expect(title)
    }

    #[test]
    fn a_structured_citation_gives_its_work_section_and_printed_page() {
        let citation = Citation::parse("src.irvine.5e-es#7.4.2:205");

        assert_eq!(citation.source_id, Some("src.irvine.5e-es"));
        assert_eq!(
            (citation.section, citation.page, citation.detail),
            (Some("7.4.2"), Some("205"), None)
        );
        assert_eq!(citation.work().map(|work| work.author), Some("Kip R. Irvine"));
    }

    #[test]
    fn what_follows_the_colon_is_a_page_only_when_it_is_a_number() {
        let named = Citation::parse("src.intel-sdm.093#vol2:MOV");
        assert_eq!(
            (named.section, named.page, named.detail),
            (Some("vol2"), None, Some("MOV"))
        );

        let section_only = Citation::parse("src.nasm.3.02#3.2.2");
        assert_eq!(
            (section_only.section, section_only.page, section_only.detail),
            (Some("3.2.2"), None, None)
        );

        let bare = Citation::parse("src.research.dos0ah");
        assert_eq!(
            (bare.source_id, bare.section, bare.page),
            (Some("src.research.dos0ah"), None, None)
        );
        assert_eq!(bare.work(), None, "the annex has no record of this work");
    }

    #[test]
    fn a_free_text_citation_is_kept_whole_and_grouped_by_its_work() {
        let citation = Citation::parse("Mano Digital Design §1.2: Binary Numbers");

        assert_eq!(citation.text, "Mano Digital Design §1.2: Binary Numbers");
        assert_eq!(
            (citation.source_id, citation.section, citation.page),
            (None, None, None)
        );
        assert_eq!(citation.work_key(), "Mano Digital Design");
        assert_eq!(
            citation.work(),
            None,
            "a citation that states no edition is not given the annex's"
        );
        assert_eq!(
            Citation::parse("Intel SDM Vol. 2A: MOV and LEA").work_key(),
            "Intel SDM Vol. 2A"
        );
        assert_eq!(
            Citation::parse("TASM 4.1 User's Guide").work_key(),
            "TASM 4.1 User's Guide"
        );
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
                work.note,
            ];
            for datum in data
                .into_iter()
                .chain(work.pages.split("; "))
                .filter(|datum| !datum.is_empty())
            {
                assert!(annex.contains(datum), "annex G does not say '{datum}' ({})", work.title);
            }
        }
    }

    // Review point 4a: the corpus cites the volume 2 of the Intel manual, which annex G did not consult.
    #[test]
    fn a_citation_of_the_sdm_volume_2_is_never_presented_as_consulted() {
        let annex = annex();
        assert!(annex.contains("| Intel SDM, volume 2 (PDF) | same | no | — | pending: AA-P0-03."));
        assert!(annex.contains("| To be located | 4 | the SDM 093 PDF,"));

        let volume_2 = Citation::parse("src.intel-sdm.093#vol2:MOV")
            .work()
            .expect("the row of the PDF");
        assert_eq!(
            (volume_2.title, volume_2.status),
            ("Intel SDM, volume 2 (PDF)", SourceStatus::Pending)
        );
        assert_eq!(
            Citation::parse("src.intel-sdm.093#vol2:MOV").work_key(),
            "src.intel-sdm.093#vol2"
        );
        // The consulted row is the official page, which no citation of the corpus is given.
        let page = work("Intel SDM (official page)");
        assert_eq!((page.status, page.source_id), (SourceStatus::Consulted, None));
        // The annex has no row for the other volumes, so their citations carry no status at all.
        for other in [
            "src.intel-sdm.093#vol1:3.4.1",
            "src.intel-sdm.093#vol3a:2.5",
            "src.intel-sdm.093",
        ] {
            assert_eq!(Citation::parse(other).work(), None, "{other}");
            assert_eq!(Citation::parse(other).work_key(), "src.intel-sdm.093");
        }
        let cited: Vec<_> = corpus_citations(Corpus::get())
            .into_iter()
            .map(Citation::parse)
            .collect();
        assert!(cited.iter().any(|citation| citation.work() == Some(volume_2)));
        for citation in cited
            .iter()
            .filter(|citation| citation.source_id == Some("src.intel-sdm.093"))
        {
            assert_ne!(
                citation.work().map(|work| work.status),
                Some(SourceStatus::Consulted),
                "{}",
                citation.text
            );
        }
    }

    // Review point 4b: annex G links one identifier to a work; every other link is marked as inferred.
    #[test]
    fn only_the_identifier_annex_g_gives_is_linked_without_the_inferred_mark() {
        let annex = annex();
        let mut linked = 0;
        for work in ANNEX_WORKS {
            match work.source_id {
                Some(id) => {
                    assert_eq!(work.inferred, !annex.contains(id), "{id}");
                    linked += 1;
                }
                None => assert!(!work.inferred, "{} has no link to mark", work.title),
            }
        }
        assert_eq!(linked, 4);
        assert!(annex.contains("\"id\": \"src.irvine.5e-es\""));
        assert!(!work("Lenguaje ensamblador para computadoras basadas en Intel").inferred);
        for inferred in [
            "Organización y arquitectura de computadores",
            "NASM manual",
            "Intel SDM, volume 2 (PDF)",
        ] {
            assert!(work(inferred).inferred, "{inferred}");
        }
    }

    // Review point 4c: the qualifiers of the annex are kept, and no book or web source of the annex is left out.
    #[test]
    fn the_list_keeps_the_qualifiers_of_annex_g_and_leaves_none_of_its_works_out() {
        let annex = annex();
        assert_eq!(
            work("Lenguaje ensamblador para computadoras basadas en Intel").pages,
            "756 PDF pages; body offset: PDF page = printed page + 32"
        );
        assert!(annex.contains("756 PDF pages · extractable text · body offset: PDF page = printed page + 32"));
        assert_eq!(work("NASM manual").url, "nasm.us/doc/nasmdoc2.html, nasmdoc3.html");
        assert!(annex.contains("| NASM manual | nasm.us/doc/nasmdoc2.html, nasmdoc3.html |"));

        let listed: BTreeSet<&str> = ANNEX_WORKS.iter().map(|work| work.annex_section).collect();
        let books: BTreeSet<&str> = annex
            .lines()
            .filter_map(|line| line.strip_prefix("### ")?.split(' ').next())
            .collect();
        let books: BTreeSet<&str> = books
            .into_iter()
            .filter(|heading| heading.starts_with("G.2."))
            .collect();
        assert_eq!(books.len(), 6, "{books:?}");
        assert!(
            books.is_subset(&listed),
            "a book of §G.2 is not listed: {books:?} against {listed:?}"
        );

        let table = annex
            .split("## G.3")
            .nth(1)
            .and_then(|rest| rest.split("\n---").next())
            .expect("§G.3");
        let rows: Vec<&str> = table
            .lines()
            .filter_map(|line| line.strip_prefix("| ")?.split(" | ").next())
            .filter(|cell| *cell != "Source" && !cell.starts_with('-'))
            .collect();
        let web: Vec<&str> = ANNEX_WORKS
            .iter()
            .filter(|work| work.annex_section == "G.3")
            .map(|work| work.title)
            .collect();
        assert_eq!(
            web, rows,
            "the web sources are the rows of the table of §G.3, in its order"
        );
        assert!(
            ANNEX_WORKS
                .iter()
                .any(|work| work.note == "copy with the excluded topics highlighted")
        );
        assert_eq!(
            ANNEX_WORKS
                .iter()
                .filter(|work| work.status == SourceStatus::Outside)
                .count(),
            2
        );
        assert!(
            annex.contains(
                "| Available but outside the assignment | 2 | Patterson and Hennessy, \"Compuertas Lógicas\" |"
            )
        );
    }

    #[test]
    fn every_reference_work_comes_from_annex_g_or_from_a_citation_of_the_corpus() {
        let corpus = Corpus::get();
        let raw: String = embedded_resources().iter().map(|(_, content)| *content).collect();
        let works = reference_works(corpus);
        let keys: BTreeSet<&str> = works.iter().map(|work| work.key.as_str()).collect();

        assert_eq!(keys.len(), works.len(), "two works share a key");
        assert!(
            works.len() > ANNEX_WORKS.len(),
            "the corpus cites works the annex does not describe"
        );
        for work in &works {
            match work.annex {
                Some(annex) => assert!(ANNEX_WORKS.contains(annex)),
                None => assert!(
                    !work.citations.is_empty(),
                    "{} is in neither the annex nor the corpus",
                    work.key
                ),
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
        assert_eq!(
            works.iter().map(|work| work.citation_count).sum::<usize>(),
            citations.len()
        );
        for citation in citations {
            let owners = works
                .iter()
                .filter(|work| work.citations.iter().any(|own| own == citation))
                .count();
            assert_eq!(owners, 1, "{citation}");
        }
    }

    #[test]
    fn the_works_the_corpus_cites_by_identifier_carry_the_annex_record() {
        let works = reference_works(Corpus::get());
        let irvine = works
            .iter()
            .find(|work| work.key == "src.irvine.5e-es")
            .expect("Irvine");

        assert_eq!(irvine.annex.map(|annex| annex.edition), Some("5th ed."));
        assert!(
            irvine
                .citations
                .iter()
                .any(|citation| citation == "src.irvine.5e-es#7.4.2:205")
        );
        let unknown = works
            .iter()
            .find(|work| work.key == "src.undocumented-pc")
            .expect("a work without a record");
        assert_eq!(unknown.annex, None);
        let other_volumes = works
            .iter()
            .find(|work| work.key == "src.intel-sdm.093")
            .expect("volumes 1 and 3A");
        assert_eq!(other_volumes.annex, None);
        assert!(
            other_volumes
                .citations
                .iter()
                .all(|citation| !citation.contains("#vol2"))
        );
    }
}

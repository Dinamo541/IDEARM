// A small knowledge base with the shape of the real one, for the browser workbench (`pnpm dev`) and for the
// tests of the Academic Center. Its texts are samples in two languages; its sources repeat real citations of
// the corpus and two records of annex G, so nothing here adds bibliographic data.
import type { KnowledgeCatalog } from "../contract/generated/KnowledgeCatalog";
import type { KnowledgeEntry } from "../contract/generated/KnowledgeEntry";
import type { KnowledgeFilter } from "../contract/generated/KnowledgeFilter";
import type { KnowledgeItem } from "../contract/generated/KnowledgeItem";
import type { KnowledgeSearchResult } from "../contract/generated/KnowledgeSearchResult";
import type { KnowledgeSource } from "../contract/generated/KnowledgeSource";
import type { ReferenceWork } from "../contract/generated/ReferenceWork";
import type { KnowledgeApi } from "./center";

type Pair = [english: string, spanish: string];

interface Sample {
  id: string;
  kind: string;
  title: string;
  /** The value of the filter of its layer, with its name in both languages. */
  facet?: { value: string; label: Pair };
  summary: Pair;
  description: Pair;
  /** The architectures it is valid in. */
  bitness: number[];
  /** The first CPU that has it, as an index of `CPUS`; the 8086 when absent. */
  cpu?: number;
  /** The backends that cannot run it. */
  unavailableOn?: string[];
  /** A code the UI titles after the subtitle. */
  place?: string;
  /** The dialects that have it; none means all of them. */
  dialects?: string[];
  example?: string;
  related?: string[];
  sources: string[];
}

const DATA_TRANSFER = { value: "DATA_TRANSFER", label: ["Data Transfer", "Transferencia de Datos"] as Pair };
const ARITHMETIC = { value: "ARITHMETIC", label: ["Arithmetic", "Aritmética"] as Pair };
const BITS = { value: "BIT_MANIPULATION", label: ["Bit Scanning & Manipulation", "Exploración y Manipulación de Bits"] as Pair };
const FLOATING = { value: "FLOATING_POINT", label: ["Floating Point (x87)", "Coma Flotante (x87)"] as Pair };
const GENERAL = { value: "G1_GENERAL", label: ["General-purpose registers", "Registros de propósito general"] as Pair };
const SEGMENT = { value: "G3_SEGMENT", label: ["Segment registers", "Registros de segmento"] as Pair };
const DIRECTIVE = { value: "DIRECTIVE", label: ["Directive", "Directiva"] as Pair };
const OPERATOR = { value: "OPERATOR", label: ["Operator", "Operador"] as Pair };

const FACETS: Record<string, Array<{ value: string; label: Pair }>> = {
  instruction: [DATA_TRANSFER, ARITHMETIC, BITS, FLOATING],
  register: [GENERAL, SEGMENT],
  syntax: [DIRECTIVE, OPERATOR],
};

const SAMPLES: Sample[] = [
  {
    id: "x86.instr.mov",
    kind: "instruction",
    title: "MOV",
    facet: DATA_TRANSFER,
    summary: ["Copies the source operand into the destination.", "Copia el operando fuente en el destino."],
    description: ["The source is not changed and no flag is affected.", "El origen no cambia y ninguna bandera se modifica."],
    bitness: [16, 32, 64],
    example: "mov ax, bx",
    related: ["x86.instr.div"],
    sources: ["src.intel-sdm.093#vol2:MOV", "src.irvine.5e-es"],
  },
  {
    id: "x86.instr.div",
    kind: "instruction",
    title: "DIV",
    facet: ARITHMETIC,
    summary: ["Unsigned division of the accumulator.", "División sin signo del acumulador."],
    description: ["Divides AX, DX:AX or EDX:EAX by the operand.", "Divide AX, DX:AX o EDX:EAX entre el operando."],
    bitness: [16, 32, 64],
    example: "div bl",
    sources: ["src.intel-sdm.093#vol2:DIV", "src.irvine.5e-es#7.4.2:205"],
  },
  {
    id: "x86.instr.aaa",
    kind: "instruction",
    title: "AAA",
    facet: ARITHMETIC,
    summary: ["ASCII adjust after addition.", "Ajuste ASCII después de la suma."],
    description: ["Not valid in 64-bit mode.", "No es válida en modo de 64 bits."],
    bitness: [16, 32],
    sources: ["src.intel-sdm.093#vol2:AAA"],
  },
  {
    id: "x86.instr.bsf",
    kind: "instruction",
    title: "BSF",
    facet: BITS,
    summary: ["Finds the lowest set bit.", "Busca el bit activo más bajo."],
    description: ["It needs a 80386 or later.", "Necesita un 80386 o posterior."],
    bitness: [32, 64],
    cpu: 3,
    sources: ["src.intel-sdm.093#vol2:BSF"],
  },
  {
    id: "x86.instr.fsqrt",
    kind: "instruction",
    title: "FSQRT",
    facet: FLOATING,
    summary: ["Square root of ST(0).", "Raíz cuadrada de ST(0)."],
    description: ["The built-in emulator has no x87 coprocessor.", "El emulador integrado no tiene coprocesador x87."],
    bitness: [16, 32, 64],
    unavailableOn: ["emu8086"],
    sources: ["src.intel-sdm.093#vol2:FSQRT"],
  },
  {
    id: "x86.reg.ax",
    kind: "register",
    title: "AX",
    facet: GENERAL,
    summary: ["Accumulator; AH and AL are its halves.", "Acumulador; AH y AL son sus mitades."],
    description: ["The 16-bit view of RAX.", "La vista de 16 bits de RAX."],
    bitness: [16],
    related: ["x86.reg.rax"],
    sources: ["src.intel-sdm.093#vol1:3.4.1"],
  },
  {
    id: "x86.reg.rax",
    kind: "register",
    title: "RAX",
    facet: GENERAL,
    summary: ["The 64-bit accumulator.", "El acumulador de 64 bits."],
    description: ["Writing EAX clears its upper half.", "Escribir EAX pone a cero su mitad alta."],
    bitness: [64],
    related: ["x86.reg.ax"],
    sources: ["src.intel-sdm.093#vol1:3.4.1.1"],
  },
  {
    id: "x86.reg.ds",
    kind: "register",
    title: "DS",
    facet: SEGMENT,
    summary: ["Data segment register.", "Registro del segmento de datos."],
    description: ["The default segment of most memory operands.", "El segmento por omisión de casi todo operando de memoria."],
    bitness: [16],
    sources: ["src.intel-sdm.093#vol1:3.4.2"],
  },
  {
    id: "syntax.masm.dir.model",
    kind: "syntax",
    title: ".MODEL",
    facet: DIRECTIVE,
    summary: ["Selects the memory model of the program.", "Elige el modelo de memoria del programa."],
    description: ["A MASM and TASM directive.", "Una directiva de MASM y TASM."],
    bitness: [16, 32, 64],
    dialects: ["MASM", "TASM"],
    example: ".MODEL small",
    sources: ["src.irvine.5e-es#3.4:62"],
  },
  {
    id: "syntax.nasm.op.rel",
    kind: "syntax",
    title: "REL",
    facet: OPERATOR,
    summary: ["RIP-relative addressing.", "Direccionamiento relativo a RIP."],
    description: ["A NASM keyword of 64-bit code.", "Una palabra clave de NASM para código de 64 bits."],
    bitness: [64],
    dialects: ["NASM"],
    sources: ["src.nasm.3.02#3.3"],
  },
  {
    id: "dos.int21.09h",
    kind: "service",
    title: "INT 21h AH=09h",
    summary: ["Prints a string that ends with '$'.", "Imprime una cadena terminada en '$'."],
    description: ["DS:DX points to the string.", "DS:DX apunta a la cadena."],
    bitness: [16, 32],
    place: "vectorStatus.DOS_KERNEL",
    example: "mov ah, 09h\nint 21h",
    sources: ["src.irvine.5e-es#13.2.3:442"],
  },
  {
    id: "cpu.exc.00h",
    kind: "exception",
    title: "INT 00h",
    summary: ["Divide Error Exception (#DE).", "Excepción de error de división (#DE)."],
    description: ["Raised by DIV or IDIV.", "La generan DIV o IDIV."],
    bitness: [16, 32, 64],
    place: "vectorStatus.ARCHITECTURAL_CPU",
    related: ["x86.instr.div"],
    sources: ["Intel SDM Vol 3A §6.15 (Interrupt 0)", "Irvine Assembly Language §7.4"],
  },
  {
    id: "concept.mem.segmentation",
    kind: "concept",
    title: "Segmentation",
    summary: ["An address is a segment and an offset.", "Una dirección es un segmento y un desplazamiento."],
    description: ["Real mode forms a 20-bit address.", "El modo real forma una dirección de 20 bits."],
    bitness: [16, 32, 64],
    place: "topic.MEMORY",
    related: ["x86.reg.ds"],
    sources: [],
  },
  {
    id: "path.r1.read_instruction",
    kind: "path",
    title: "1. Reading an Instruction",
    summary: ["The student names each part of an instruction.", "El estudiante nombra cada parte de una instrucción."],
    description: ["", ""],
    bitness: [16, 32, 64],
    place: "level.BASIC",
    related: ["x86.instr.mov", "concept.mem.segmentation"],
    sources: ["Intel SDM Vol. 1 §3.7.5: Operand Addressing"],
  },
];

const pick = (pair: Pair, locale: string) => pair[locale.startsWith("es") ? 1 : 0];
const byReference = (reference: string) => {
  const wanted = reference.trim().toLowerCase();
  return SAMPLES.find((sample) => sample.id === wanted || sample.title.toLowerCase() === wanted) ?? null;
};

const CPU_NAMES = ["8086", "80186", "80286", "80386", "80486", "Pentium", "P6", "x86-64"];

// The rules of the real backend, in small.

/** The context of the filter: architecture, CPU, dialect and backend. It applies to every list. */
function inContext(filter: KnowledgeFilter, sample: Sample): boolean {
  const cpu = filter.cpu ? CPU_NAMES.indexOf(filter.cpu) : -1;
  return (
    (filter.bitness === 0 || sample.bitness.includes(filter.bitness)) &&
    (cpu < 0 || sample.kind !== "instruction" || (sample.cpu ?? 0) <= cpu) &&
    (filter.dialect === "COMMON" || !sample.dialects || sample.dialects.includes(filter.dialect)) &&
    (!filter.backend || !sample.unavailableOn?.includes(filter.backend))
  );
}

/** What a search matches: the name and the summary in the language asked for. */
function found(sample: Sample, query: string, locale: string): boolean {
  return `${sample.title} ${pick(sample.summary, locale)}`.toLowerCase().includes(query.trim().toLowerCase());
}

/** Whether the list of its layer has the sample: context, the filter of the layer and the text. */
function admits(filter: KnowledgeFilter, sample: Sample): boolean {
  const facet = sample.kind === "instruction" ? filter.category : sample.kind === "register" ? filter.registerGroup : sample.kind === "syntax" ? filter.syntaxClass : null;
  const query = filter.query.trim().toLowerCase();
  return inContext(filter, sample) && (!facet || sample.facet?.value === facet) && (query === "" || `${sample.title} ${sample.id} ${sample.summary.join(" ")}`.toLowerCase().includes(query));
}

/** Whether the panel shows the sample: in the search results while there is a text, in its layer otherwise. */
function shows(filter: KnowledgeFilter, sample: Sample, locale: string): boolean {
  return filter.query.trim() === "" ? admits(filter, sample) : inContext(filter, sample) && found(sample, filter.query, locale);
}

function listed(sample: Sample, locale: string): KnowledgeSearchResult {
  const subtitle = sample.facet ? pick(sample.facet.label, locale) : sample.kind === "service" ? "DOS" : sample.kind === "exception" ? "CPU" : "";
  return { id: sample.id, title: sample.title, subtitle, subtitleCode: sample.place ?? null, kind: sample.kind, summary: pick(sample.summary, locale), score: 0 };
}

const item = (tag: string, fields: Partial<KnowledgeItem>): KnowledgeItem => ({ tag, label: "", text: "", value: "", link: null, items: [], ...fields });

const IRVINE = "Kip R. Irvine, Lenguaje ensamblador para computadoras basadas en Intel, 5th ed.";

function source(citation: string): KnowledgeSource {
  if (!citation.startsWith("src.")) {
    const cut = citation.indexOf(" §");
    return { citation, workKey: cut < 0 ? citation : citation.slice(0, cut), work: "", status: null, inferred: false, section: null, page: null, detail: null };
  }
  const [id, locator = ""] = citation.split("#");
  const [section, rest = ""] = locator.split(":");
  const page = /^\d+$/.test(rest) ? rest : null;
  // The volume 2 of the Intel manual is a record of its own in annex G, which did not consult it.
  const volume2 = id === "src.intel-sdm.093" && section === "vol2";
  const workKey = volume2 ? SDM_VOLUME_2.key : id;
  return {
    citation,
    workKey,
    work: workKey === "src.irvine.5e-es" ? IRVINE : volume2 ? SDM_VOLUME_2.title : "",
    status: workKey === "src.irvine.5e-es" ? "consulted" : volume2 ? "pending" : null,
    inferred: volume2,
    section: section || null,
    page,
    detail: page || rest === "" ? null : rest,
  };
}

function entry(sample: Sample, locale: string, filter: KnowledgeFilter | null): KnowledgeEntry {
  const badges = [
    ...(sample.facet ? [item(facetTag(sample.kind), { value: sample.facet.value, label: pick(sample.facet.label, locale) })] : []),
    ...(sample.kind === "instruction" ? [16, 32, 64].map((bits) => item("bitness", { value: String(bits), text: sample.bitness.includes(bits) ? "valid" : "invalid" })) : []),
    ...(sample.dialects ?? []).map((dialect) => item("dialect", { value: dialect, label: dialect })),
    item("level", { value: "BASIC" }),
  ];
  const description = pick(sample.description, locale);
  return {
    id: sample.id,
    title: sample.title,
    kind: sample.kind,
    summary: pick(sample.summary, locale),
    badges,
    sections: [
      ...(description ? [{ kind: "description", items: [item("text", { text: description })] }] : []),
      ...(sample.kind === "instruction" ? [{ kind: "flags", items: [] }] : []),
      ...(sample.example ? [{ kind: "example", items: [item("code", { text: sample.example })] }] : []),
    ],
    related: (sample.related ?? []).map((id) => ({ id, title: byReference(id)?.title ?? id })),
    sources: sample.sources.map(source),
    shownByFilter: filter === null || shows(filter, sample, locale),
  };
}

function facetTag(kind: string): string {
  return kind === "instruction" ? "category" : kind === "register" ? "registerGroup" : "syntaxClass";
}

const ANNEX_IRVINE: ReferenceWork = {
  key: "src.irvine.5e-es",
  annexSection: "G.2.1",
  author: "Kip R. Irvine",
  title: "Lenguaje ensamblador para computadoras basadas en Intel",
  originalTitle: "Assembly Language for Intel-Based Computers",
  edition: "5th ed.",
  pages: "756 PDF pages; PDF page = printed page + 32",
  url: "",
  revision: "",
  note: "",
  status: "consulted",
  inferred: false,
  citations: [],
  citationCount: 0,
};

const SDM_VOLUME_2: ReferenceWork = {
  ...ANNEX_IRVINE,
  key: "src.intel-sdm.093#vol2",
  annexSection: "G.3",
  author: "",
  title: "Intel SDM, volume 2 (PDF)",
  originalTitle: "",
  edition: "",
  pages: "",
  status: "pending",
  inferred: true,
};

function sources(): ReferenceWork[] {
  const works = new Map<string, ReferenceWork>([ANNEX_IRVINE, SDM_VOLUME_2].map((work) => [work.key, { ...work, citations: [] }]));
  for (const cited of SAMPLES.flatMap((sample) => sample.sources).map(source)) {
    const blank = { key: cited.workKey, annexSection: null, author: "", title: "", originalTitle: "", edition: "", pages: "", url: "", revision: "", note: "", status: null, inferred: false, citations: [], citationCount: 0 };
    const work = works.get(cited.workKey) ?? blank;
    works.set(cited.workKey, { ...work, citations: [...new Set([...work.citations, cited.citation])].sort(), citationCount: work.citationCount + 1 });
  }
  return [...works.values()];
}

/** The samples as search results, for the hover of the mock editor to link to. */
export const MOCK_KNOWLEDGE: KnowledgeSearchResult[] = SAMPLES.map((sample) => listed(sample, "en"));

export const mockKnowledgeApi = {
  searchKnowledge: (query: string, limit: number, locale: string, filter: KnowledgeFilter | null = null) => {
    // A search crosses every layer: the context of the filter applies, the filter of a layer does not.
    const context: KnowledgeFilter = { bitness: 0, cpu: null, dialect: "COMMON", backend: null, category: null, registerGroup: null, syntaxClass: null, ...filter, query };
    const hits = SAMPLES.filter((sample) => inContext(context, sample) && found(sample, query, locale));
    return Promise.resolve(query.trim() === "" ? [] : hits.slice(0, limit).map((sample) => listed(sample, locale)));
  },
  browseKnowledge: (kind: string, filter: KnowledgeFilter, locale: string): Promise<KnowledgeCatalog> => {
    const layer = SAMPLES.filter((sample) => sample.kind === kind);
    return Promise.resolve({
      items: layer.filter((sample) => admits(filter, sample)).map((sample) => listed(sample, locale)),
      facets: (FACETS[kind] ?? []).map((facet) => ({ value: facet.value, label: pick(facet.label, locale) })),
      total: layer.length,
    });
  },
  knowledgeEntry: (reference: string, locale: string, filter: KnowledgeFilter | null = null) => {
    const sample = byReference(reference);
    return Promise.resolve(sample ? entry(sample, locale, filter) : null);
  },
  knowledgeSources: () => Promise.resolve(sources()),
} satisfies KnowledgeApi;

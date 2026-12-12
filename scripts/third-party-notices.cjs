// Writes idearm-next/THIRD-PARTY-NOTICES.txt: every Rust crate and npm package that ships inside the app,
// with its license and the license files it carries, and the bundled font.
//
//   node scripts/third-party-notices.cjs           writes the file
//   node scripts/third-party-notices.cjs --check   exits 1 when the file is out of date
//
// It needs what a build needs: `pnpm install` done in idearm-next/app, and cargo with the crates downloaded.
// It reads Cargo's metadata and node_modules; it downloads nothing itself.
const { execFileSync } = require("child_process");
const crypto = require("crypto");
const fs = require("fs");
const path = require("path");

const product = path.join(__dirname, "..", "idearm-next");
const app = path.join(product, "app");
const output = path.join(product, "THIRD-PARTY-NOTICES.txt");

/** The systems the packages are built for (ADR-028). */
const PLATFORMS = ["x86_64-pc-windows-msvc", "x86_64-unknown-linux-gnu"];
const LICENSE_FILE = /^(licen[sc]e|copying|notice|unlicense|copyright)/i;

/** The license files in a package's folder, as one text. */
function licenseTexts(folder) {
  return fs
    .readdirSync(folder)
    .filter((name) => LICENSE_FILE.test(name) && fs.statSync(path.join(folder, name)).isFile())
    .sort()
    .map((name) => ({ name, text: fs.readFileSync(path.join(folder, name), "utf8").replace(/\r\n?/g, "\n").trim() }))
    .filter((file) => file.text !== "");
}

/** The crates the shell links on each platform: its normal dependencies, without the workspace's own crates. */
function rustCrates() {
  const found = new Map();
  for (const platform of PLATFORMS) {
    const metadata = JSON.parse(
      execFileSync("cargo", ["metadata", "--format-version", "1", "--locked", "--filter-platform", platform], {
        cwd: product,
        maxBuffer: 256 * 1024 * 1024,
      }).toString(),
    );
    const packages = new Map(metadata.packages.map((item) => [item.id, item]));
    const nodes = new Map(metadata.resolve.nodes.map((node) => [node.id, node]));
    const shell = metadata.packages.find((item) => item.manifest_path.replace(/\\/g, "/").endsWith("app/src-tauri/Cargo.toml"));
    if (!shell) throw new Error("the shell's package was not found in the workspace");
    const pending = [shell.id];
    const seen = new Set(pending);
    while (pending.length > 0) {
      for (const dependency of nodes.get(pending.pop()).deps) {
        // Build scripts and tests are not in the program.
        if (!dependency.dep_kinds.some((kind) => kind.kind === null) || seen.has(dependency.pkg)) continue;
        seen.add(dependency.pkg);
        pending.push(dependency.pkg);
      }
    }
    for (const id of seen) {
      const item = packages.get(id);
      if (metadata.workspace_members.includes(id)) continue;
      found.set(`${item.name} ${item.version}`, {
        name: item.name,
        version: item.version,
        license: item.license ?? "see its license file",
        url: item.repository ?? item.homepage ?? `https://crates.io/crates/${item.name}`,
        files: licenseTexts(path.dirname(item.manifest_path)),
      });
    }
  }
  return [...found.values()];
}

/** The npm packages the frontend bundles: the app's dependencies and theirs, read from node_modules. */
function npmPackages() {
  const found = new Map();
  const visit = (name, from) => {
    const link = path.join(from, "node_modules", ...name.split("/"));
    if (!fs.existsSync(link)) return; // An optional package that this system does not install.
    const folder = fs.realpathSync(link);
    const manifest = JSON.parse(fs.readFileSync(path.join(folder, "package.json"), "utf8"));
    const key = `${manifest.name} ${manifest.version}`;
    if (found.has(key)) return;
    const repository = typeof manifest.repository === "string" ? manifest.repository : manifest.repository?.url;
    found.set(key, {
      name: manifest.name,
      version: manifest.version,
      license: typeof manifest.license === "string" ? manifest.license : (manifest.license?.type ?? "see its license file"),
      url: (repository ?? manifest.homepage ?? `https://www.npmjs.com/package/${manifest.name}`).replace(/^git\+/, "").replace(/\.git$/, ""),
      files: licenseTexts(folder),
    });
    // pnpm puts a package's own dependencies next to it: <store>/node_modules/<name> and its siblings.
    const siblings = path.resolve(folder, ...manifest.name.split("/").map(() => ".."), "..");
    for (const dependency of Object.keys({ ...manifest.dependencies, ...manifest.optionalDependencies })) visit(dependency, siblings);
  };
  const manifest = JSON.parse(fs.readFileSync(path.join(app, "package.json"), "utf8"));
  for (const name of Object.keys(manifest.dependencies)) visit(name, app);
  return [...found.values()];
}

const byName = (a, b) => (a.name === b.name ? a.version.localeCompare(b.version) : a.name.localeCompare(b.name));
const crates = rustCrates().sort(byName);
const packages = npmPackages().sort(byName);
const font = {
  name: "JetBrains Mono (Regular, Italic, Bold)",
  version: "bundled font files",
  license: "OFL-1.1",
  url: "https://github.com/JetBrains/JetBrainsMono",
  files: [{ name: "JetBrainsMono-OFL.txt", text: fs.readFileSync(path.join(app, "src", "assets", "fonts", "JetBrainsMono-OFL.txt"), "utf8").replace(/\r\n?/g, "\n").trim() }],
};

const lines = [
  "IDEARM third-party notices",
  "==========================",
  "",
  "IDEARM is released under the MIT License (see LICENSE). The app also contains the components listed below,",
  "each under its own license. A component offered under several licenses (\"MIT OR Apache-2.0\") is used under",
  "any one of them. The list covers the Windows and the Linux packages, so a few entries are in only one.",
  "",
  "This file is generated: node scripts/third-party-notices.cjs",
  "",
];
const list = (title, items) => {
  lines.push(title, "-".repeat(title.length), "");
  for (const item of items) lines.push(`${item.name} ${item.version}`, `  License: ${item.license}`, `  ${item.url}`, "");
};
list(`Rust crates (${crates.length})`, crates);
list(`npm packages (${packages.length})`, packages);
list("Fonts", [font]);

// The license files, each text once, with the components that carry it.
const texts = new Map();
for (const item of [...crates, ...packages, font]) {
  for (const file of item.files) {
    const key = crypto.createHash("sha256").update(file.text.replace(/\s+/g, " ")).digest("hex");
    if (!texts.has(key)) texts.set(key, { text: file.text, owners: [] });
    texts.get(key).owners.push(`${item.name} ${item.version} (${file.name})`);
  }
}
lines.push("License texts", "-------------", "");
for (const { text, owners } of texts.values()) {
  lines.push("=".repeat(100), ...owners, "=".repeat(100), "", text, "");
}
const without = [...crates, ...packages].filter((item) => item.files.length === 0).map((item) => `${item.name} ${item.version}`);
if (without.length > 0) {
  lines.push("=".repeat(100), "Components whose package holds no license file; their license is the one named in the lists above:", "");
  lines.push(...without, "");
}

const content = lines.join("\n");
if (process.argv.includes("--check")) {
  const current = fs.existsSync(output) ? fs.readFileSync(output, "utf8") : "";
  if (current !== content) {
    console.error("THIRD-PARTY-NOTICES.txt is out of date: run node scripts/third-party-notices.cjs");
    process.exit(1);
  }
  console.log("THIRD-PARTY-NOTICES.txt is up to date.");
} else {
  fs.writeFileSync(output, content);
  console.log(`${crates.length} crates, ${packages.length} npm packages, ${texts.size} license texts: ${path.relative(process.cwd(), output)}`);
}

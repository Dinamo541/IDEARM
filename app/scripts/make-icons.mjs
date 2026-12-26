// Generates src-tauri/icons from the logo sources in src/assets/logo (ADR-022). Run in app/: node scripts/make-icons.mjs
//
// `tauri icon` draws every size from one picture. The logo has a drawing per range of sizes, so this script
// asks it for the whole set from the full logo and then replaces the small sizes, and writes icon.ico itself.
import { execSync } from "node:child_process";
import { copyFileSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";

const app = join(dirname(fileURLToPath(import.meta.url)), "..");
const logo = (name) => join(app, "src", "assets", "logo", name);
const icons = join(app, "src-tauri", "icons");

/** The drawing for each size in pixels: the mark alone, the mark with thick brackets, the full logo. */
const sourceFor = (size) =>
  logo(size <= 16 ? "idearm-16.svg" : size <= 24 ? "idearm-24.svg" : size <= 48 ? "idearm-32.svg" : "idearm-full.svg");

/** The sizes inside icon.ico: the title bar and the taskbar pick 16 to 48, the Start menu and Explorer 256. */
const ICO_SIZES = [16, 24, 32, 48, 256];

/** The PNG files of the set that are smaller than 64 pixels, with their sizes. */
const SMALL_PNGS = { "32x32.png": 32, "Square30x30Logo.png": 30, "Square44x44Logo.png": 44, "StoreLogo.png": 50 };

const tauriIcon = (...args) => execSync(["pnpm", "exec", "tauri", "icon", ...args].join(" "), { cwd: app, stdio: "pipe" });

const scratch = mkdtempSync(join(tmpdir(), "idearm-icons-"));
try {
  // The whole set, icon.icns included, from the full logo. The mobile sets are not used.
  tauriIcon(`"${logo("idearm-full.svg")}"`);
  for (const mobile of ["android", "ios"]) rmSync(join(icons, mobile), { recursive: true, force: true });

  /** A PNG of the size, drawn from the source for that size. */
  const png = (size) => {
    const folder = join(scratch, String(size));
    tauriIcon(`"${sourceFor(size)}"`, "-p", String(size), "-o", `"${folder}"`);
    return join(folder, `${size}x${size}.png`);
  };

  for (const [name, size] of Object.entries(SMALL_PNGS)) copyFileSync(png(size), join(icons, name));

  // An .ico file is a directory of images; each one here is a PNG, which Windows reads at every size.
  const images = ICO_SIZES.map((size) => ({ size, data: readFileSync(png(size)) }));
  const header = Buffer.alloc(6 + 16 * images.length);
  header.writeUInt16LE(1, 2);
  header.writeUInt16LE(images.length, 4);
  let offset = header.length;
  images.forEach(({ size, data }, index) => {
    const entry = 6 + 16 * index;
    header.writeUInt8(size === 256 ? 0 : size, entry);
    header.writeUInt8(size === 256 ? 0 : size, entry + 1);
    header.writeUInt16LE(1, entry + 4);
    header.writeUInt16LE(32, entry + 6);
    header.writeUInt32LE(data.length, entry + 8);
    header.writeUInt32LE(offset, entry + 12);
    offset += data.length;
  });
  writeFileSync(join(icons, "icon.ico"), Buffer.concat([header, ...images.map((image) => image.data)]));
  console.log(`Wrote ${icons}: icon.ico with ${ICO_SIZES.join(", ")} px, the PNG set and icon.icns.`);
} finally {
  rmSync(scratch, { recursive: true, force: true });
}

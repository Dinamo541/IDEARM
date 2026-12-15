//! Inspects executable files to tell what hosts them and which version they are,
//! without running them: a 16-bit DOS program cannot run on 64-bit Windows.

use std::fs::{self, File};
use std::io::{self, Read, Seek, SeekFrom};
use std::path::Path;
use std::sync::LazyLock;

use idearm_domain::execution::dosbox;
use idearm_domain::model::HostKind;
use regex::Regex;
use sha2::{Digest, Sha256};

const MAX_SCAN_BYTES: u64 = 512 * 1024;
const MAX_RESOURCE_SCAN_BYTES: u64 = 4 * 1024 * 1024;
const MAX_IDENTITY_SCAN_BYTES: u64 = 64 * 1024 * 1024;

fn pattern(expression: &str) -> Regex {
    Regex::new(expression).expect("a valid pattern")
}

static TASM_VERSION: LazyLock<Regex> = LazyLock::new(|| pattern(r"(?i)Turbo\s+Assembler\s+Version\s+([0-9.]+)"));
static TLINK_VERSION: LazyLock<Regex> = LazyLock::new(|| pattern(r"(?i)Turbo\s+Link\s+Version\s+([0-9.]+)"));
static ML_VERSION: LazyLock<Regex> = LazyLock::new(|| pattern(r"(?i)Macro\s+Assembler\s+Version\s+([0-9.]+)"));
static LINK_VERSION: LazyLock<Regex> = LazyLock::new(|| pattern(r"(?i)Linker\s+Version\s+([0-9.]+)"));
static DOSBOX_VERSION: LazyLock<Regex> =
    LazyLock::new(|| pattern(r"(?i)DOSBox(?:-X|-staging)?(?:\s+version)?\s+([0-9.]+)"));
static PRODUCT_VERSION: LazyLock<Regex> = LazyLock::new(|| pattern(r"^\d+(?:[.,]\d+)+"));
static STAGING_TEXT: LazyLock<Regex> = LazyLock::new(|| pattern(r"dosbox-staging (\d+(?:\.\d+)+)"));
static CLASSIC_TEXT: LazyLock<Regex> = LazyLock::new(|| pattern(r"DOSBox (0\.7\d(?:-\d+)?)"));

/// Reads the headers of a program to tell what environment is needed to host it.
pub fn detect_host_kind(executable: &Path) -> io::Result<HostKind> {
    let size = fs::metadata(executable)?.len();
    if size < 64 {
        return Ok(HostKind::DosReal);
    }
    let mut file = File::open(executable)?;
    let mut magic = [0u8; 2];
    file.read_exact(&mut magic)?;

    if &magic == b"MZ" {
        // Offset 0x3C points to the PE, NE or LE header.
        let mut offset = [0u8; 4];
        file.seek(SeekFrom::Start(0x3C))?;
        file.read_exact(&mut offset)?;
        let header = u64::from(u32::from_le_bytes(offset));
        if (64..=0x7FFF_FFFF).contains(&header) && header + 4 <= size {
            let mut signature = [0u8; 4];
            file.seek(SeekFrom::Start(header))?;
            file.read_exact(&mut signature)?;
            if &signature == b"PE\0\0" {
                let mut machine = [0u8; 2];
                file.read_exact(&mut machine)?;
                // x64 or ARM64; everything else is taken for a 32-bit console program.
                let wide = matches!(u16::from_le_bytes(machine), 0x8664 | 0xAA64);
                return Ok(if wide { HostKind::Win64 } else { HostKind::Win32Console });
            }
            // NE (New Executable), LE or LX: a 16-bit or 32-bit DOS extender program.
            if matches!(&signature[..2], b"NE" | b"LE" | b"LX") {
                return Ok(HostKind::DosDpmi);
            }
        }
        return Ok(HostKind::DosReal);
    }
    // The ELF signature is 0x7F 'E' 'L' 'F'.
    Ok(if magic == [0x7F, b'E'] {
        HostKind::LinuxElf
    } else {
        HostKind::DosReal
    })
}

/// The version a tool names in its own banner text.
pub fn scan_version(executable: &Path, tool_hint: &str) -> io::Result<Option<String>> {
    let content = read_ascii_sample(executable, MAX_SCAN_BYTES)?;
    let hinted: Option<&Regex> = match tool_hint.to_lowercase().as_str() {
        "tasm" => Some(&TASM_VERSION),
        "tlink" => Some(&TLINK_VERSION),
        "ml" | "masm" => Some(&ML_VERSION),
        "link" => Some(&LINK_VERSION),
        dosbox::AUTO | dosbox::X | dosbox::STAGING | dosbox::CLASSIC => Some(&DOSBOX_VERSION),
        _ => None,
    };
    // A tool the hint does not cover may still carry one of the known banners.
    let known: [&Regex; 5] = [
        &TASM_VERSION,
        &TLINK_VERSION,
        &ML_VERSION,
        &LINK_VERSION,
        &DOSBOX_VERSION,
    ];
    let found = hinted
        .into_iter()
        .chain(known)
        .find_map(|version| version.captures(&content));
    Ok(found.map(|captures| captures[1].to_string()))
}

/// The ProductVersion a Windows program declares in its version resource. The
/// resource section usually closes the file, so only its tail is searched.
pub fn product_version(executable: &Path) -> io::Result<Option<String>> {
    let size = fs::metadata(executable)?.len();
    let length = size.min(MAX_RESOURCE_SCAN_BYTES);
    let mut file = File::open(executable)?;
    file.seek(SeekFrom::Start(size - length))?;
    let mut tail = Vec::new();
    file.take(length).read_to_end(&mut tail)?;

    let key: Vec<u8> = "ProductVersion".encode_utf16().flat_map(u16::to_le_bytes).collect();
    let occurrences: Vec<usize> = tail
        .windows(key.len())
        .enumerate()
        .filter(|(_, window)| *window == key)
        .map(|(at, _)| at)
        .collect();
    for at in occurrences.into_iter().rev() {
        // The value follows the key's terminating null and padding, as UTF-16LE text ending in a null.
        let (pairs, _) = tail[at + key.len()..].as_chunks::<2>();
        let units: Vec<u16> = pairs
            .iter()
            .map(|pair| u16::from_le_bytes(*pair))
            .skip_while(|unit| *unit == 0)
            .take_while(|unit| *unit != 0)
            .take(40)
            .collect();
        if let Some(version) = PRODUCT_VERSION.find(&String::from_utf16_lossy(&units)) {
            return Ok(Some(version.as_str().replace(',', ".")));
        }
    }
    Ok(None)
}

/// Which DOSBox a program named `dosbox` is, and its version, from the text inside the binary.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DosBoxIdentity {
    pub dialect: &'static str,
    pub version: String,
}

/// DOSBox 0.74-3 and DOSBox Staging both ship as `dosbox` or `dosbox.exe`. Each
/// binary names itself ("DOSBox 0.74-3", "dosbox-staging 0.82.2"), but beyond the
/// part [`scan_version`] reads, so the whole file is searched here.
pub fn identify_dosbox(executable: &Path) -> io::Result<Option<DosBoxIdentity>> {
    let content = read_ascii_sample(executable, MAX_IDENTITY_SCAN_BYTES)?;
    let identity = |dialect, text: &Regex| {
        text.captures(&content).map(|captures| DosBoxIdentity {
            dialect,
            version: captures[1].to_string(),
        })
    };
    Ok(identity(dosbox::STAGING, &STAGING_TEXT).or_else(|| identity(dosbox::CLASSIC, &CLASSIC_TEXT)))
}

/// The SHA-256 checksum of a file, as lower-case hexadecimal.
pub fn compute_sha256(file: &Path) -> io::Result<String> {
    let mut digest = Sha256::new();
    io::copy(&mut File::open(file)?, &mut digest)?;
    Ok(digest.finalize().iter().map(|byte| format!("{byte:02x}")).collect())
}

/// The start of a file as text: printable ASCII as it is, a space for everything else.
fn read_ascii_sample(file: &Path, max_bytes: u64) -> io::Result<String> {
    let mut bytes = Vec::new();
    File::open(file)?.take(max_bytes).read_to_end(&mut bytes)?;
    Ok(bytes
        .into_iter()
        .map(|byte| if (32..=126).contains(&byte) { byte as char } else { ' ' })
        .collect())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing::TempDir;

    fn utf16(text: &str) -> Vec<u8> {
        text.encode_utf16().flat_map(u16::to_le_bytes).collect()
    }

    #[test]
    fn detects_the_dos_real_host_kind_for_a_plain_mz() {
        let temp = TempDir::new();
        let mut mz = vec![0u8; 128];
        mz[..2].copy_from_slice(b"MZ");
        let exe = temp.write("TEST.EXE", mz);

        assert_eq!(detect_host_kind(&exe).unwrap(), HostKind::DosReal);
    }

    #[test]
    fn tells_windows_dos_extender_and_linux_programs_apart() {
        let temp = TempDir::new();
        let with_header = |signature: &[u8]| {
            let mut bytes = vec![0u8; 128];
            bytes[..2].copy_from_slice(b"MZ");
            bytes[0x3C] = 64;
            bytes[64..64 + signature.len()].copy_from_slice(signature);
            bytes
        };
        let kind = |bytes: Vec<u8>| detect_host_kind(&temp.write("program", bytes)).unwrap();

        assert_eq!(kind(with_header(b"PE\0\0\x64\x86")), HostKind::Win64);
        assert_eq!(kind(with_header(b"PE\0\0\x4C\x01")), HostKind::Win32Console);
        assert_eq!(kind(with_header(b"NE")), HostKind::DosDpmi);
        let mut elf = vec![0u8; 128];
        elf[..4].copy_from_slice(b"\x7FELF");
        assert_eq!(kind(elf), HostKind::LinuxElf);
        assert_eq!(kind(b"MZ".to_vec()), HostKind::DosReal);
    }

    #[test]
    fn extracts_the_version_string_from_binary_content() {
        let temp = TempDir::new();
        let exe = temp.write(
            "TASM.EXE",
            "Dummy header... Turbo Assembler Version 4.1 Copyright 1996 ... more data",
        );

        assert_eq!(scan_version(&exe, "tasm").unwrap().as_deref(), Some("4.1"));
        assert_eq!(
            scan_version(&exe, "td").unwrap().as_deref(),
            Some("4.1"),
            "an unknown hint tries every banner"
        );
        assert_eq!(scan_version(&temp.write("EMPTY.EXE", "MZ"), "tasm").unwrap(), None);
    }

    #[test]
    fn computes_the_sha256_checksum() {
        let temp = TempDir::new();
        let sha = compute_sha256(&temp.write("DATA.BIN", "abc")).unwrap();
        assert_eq!(sha, "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad");
    }

    #[test]
    fn reads_the_product_version_resource_of_a_windows_program() {
        let temp = TempDir::new();
        let mut content = vec![0u8; 70_000];
        for text in ["FileVersion\0\0", "1.0.0\0", "ProductVersion\0", "2026.08.31\0"] {
            content.extend(utf16(text));
        }
        content.extend([0u8; 64]);

        assert_eq!(
            product_version(&temp.write("dosbox-x.exe", content))
                .unwrap()
                .as_deref(),
            Some("2026.08.31")
        );
        assert_eq!(product_version(&temp.write("dosbox-x.exe", [0u8; 256])).unwrap(), None);
    }

    #[test]
    fn the_classic_dosbox_and_staging_are_told_apart_by_their_own_text() {
        let temp = TempDir::new();
        let classic = temp.write("dosbox.exe", "MZ padding DOSBox 0.74-3 padding");
        let staging = temp.write("staging.exe", "MZ padding dosbox-staging 0.82.2 padding");

        let identity = |dialect, version: &str| {
            Some(DosBoxIdentity {
                dialect,
                version: version.into(),
            })
        };
        assert_eq!(identify_dosbox(&classic).unwrap(), identity("dosbox-0.74", "0.74-3"));
        assert_eq!(identify_dosbox(&staging).unwrap(), identity("dosbox-staging", "0.82.2"));
    }
}

use std::fs::{self, File};
use std::io::Read;
use std::path::Path;

use crate::domain::apps::AppArch;

const MH_MAGIC_64: u32 = 0xFEED_FACF;
const FAT_MAGIC: u32 = 0xCAFE_BABE;
const FAT_MAGIC_64: u32 = 0xCAFE_BABF;
const CPU_TYPE_X86_64: u32 = 0x0100_0007;
const CPU_TYPE_ARM64: u32 = 0x0100_000C;
const MAX_FAT_ARCHES: usize = 16;

fn read_u32(slice: &[u8], big_endian: bool) -> u32 {
    let arr: [u8; 4] = [slice[0], slice[1], slice[2], slice[3]];
    if big_endian {
        u32::from_be_bytes(arr)
    } else {
        u32::from_le_bytes(arr)
    }
}

fn cputype_to_arch(cputype: u32) -> AppArch {
    match cputype {
        CPU_TYPE_ARM64 => AppArch::Arm64,
        CPU_TYPE_X86_64 => AppArch::X86_64,
        _ => AppArch::Unknown,
    }
}

fn parse_fat(bytes: &[u8], entry_size: usize, big_endian: bool) -> AppArch {
    let nfat_arch = (read_u32(&bytes[4..8], big_endian) as usize).min(MAX_FAT_ARCHES);
    let mut has_arm64 = false;
    let mut has_x86_64 = false;
    for i in 0..nfat_arch {
        let off = 8 + i * entry_size;
        if off + entry_size > bytes.len() {
            break;
        }
        match read_u32(&bytes[off..off + 4], big_endian) {
            CPU_TYPE_ARM64 => has_arm64 = true,
            CPU_TYPE_X86_64 => has_x86_64 = true,
            _ => {}
        }
    }
    match (has_arm64, has_x86_64) {
        (true, true) => AppArch::Universal,
        (true, false) => AppArch::Arm64,
        (false, true) => AppArch::X86_64,
        (false, false) => AppArch::Unknown,
    }
}

fn parse_macho_arch(bytes: &[u8]) -> AppArch {
    if bytes.len() < 8 {
        return AppArch::Unknown;
    }
    let magic_le = read_u32(&bytes[0..4], false);
    let magic_be = read_u32(&bytes[0..4], true);

    if magic_le == MH_MAGIC_64 {
        return cputype_to_arch(read_u32(&bytes[4..8], false));
    }
    if magic_be == MH_MAGIC_64 {
        return cputype_to_arch(read_u32(&bytes[4..8], true));
    }
    if magic_be == FAT_MAGIC {
        return parse_fat(bytes, 20, true);
    }
    if magic_le == FAT_MAGIC {
        return parse_fat(bytes, 20, false);
    }
    if magic_be == FAT_MAGIC_64 {
        return parse_fat(bytes, 32, true);
    }
    if magic_le == FAT_MAGIC_64 {
        return parse_fat(bytes, 32, false);
    }
    AppArch::Unknown
}

fn read_header(path: &Path) -> Option<([u8; 128], usize)> {
    let meta = fs::symlink_metadata(path).ok()?;
    if !meta.is_file() {
        return None;
    }
    let mut file = File::open(path).ok()?;
    let mut buf = [0u8; 128];
    let mut total = 0usize;
    while total < buf.len() {
        match file.read(&mut buf[total..]) {
            Ok(0) => break,
            Ok(n) => total += n,
            Err(e) if e.kind() == std::io::ErrorKind::Interrupted => continue,
            Err(_) => return None,
        }
    }
    Some((buf, total))
}

/// Detects CPU architecture from the first 128 bytes of a Mach-O executable
/// without spawning external tools like `lipo`.
pub fn detect_macho_arch(exe_path: &Path) -> AppArch {
    let Some((buf, len)) = read_header(exe_path) else {
        return AppArch::Unknown;
    };
    parse_macho_arch(&buf[..len])
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;
    use tempfile::TempDir;

    fn thin64_le(cputype: u32) -> Vec<u8> {
        let mut buf = vec![0u8; 32];
        buf[0..4].copy_from_slice(&MH_MAGIC_64.to_le_bytes());
        buf[4..8].copy_from_slice(&cputype.to_le_bytes());
        buf
    }

    fn thin64_be(cputype: u32) -> Vec<u8> {
        let mut buf = vec![0u8; 32];
        buf[0..4].copy_from_slice(&MH_MAGIC_64.to_be_bytes());
        buf[4..8].copy_from_slice(&cputype.to_be_bytes());
        buf
    }

    fn fat_universal(cputypes: &[u32]) -> Vec<u8> {
        let mut buf = Vec::new();
        buf.extend_from_slice(&FAT_MAGIC.to_be_bytes());
        buf.extend_from_slice(&(cputypes.len() as u32).to_be_bytes());
        for &ct in cputypes {
            buf.extend_from_slice(&ct.to_be_bytes());
            buf.extend_from_slice(&[0u8; 16]);
        }
        buf
    }

    fn fat_universal_le(cputypes: &[u32]) -> Vec<u8> {
        let mut buf = Vec::new();
        buf.extend_from_slice(&FAT_MAGIC.to_le_bytes());
        buf.extend_from_slice(&(cputypes.len() as u32).to_le_bytes());
        for &ct in cputypes {
            buf.extend_from_slice(&ct.to_le_bytes());
            buf.extend_from_slice(&[0u8; 16]);
        }
        buf
    }

    fn fat64_universal(cputypes: &[u32]) -> Vec<u8> {
        let mut buf = Vec::new();
        buf.extend_from_slice(&FAT_MAGIC_64.to_be_bytes());
        buf.extend_from_slice(&(cputypes.len() as u32).to_be_bytes());
        for &ct in cputypes {
            buf.extend_from_slice(&ct.to_be_bytes());
            buf.extend_from_slice(&[0u8; 28]);
        }
        buf
    }

    #[test]
    fn detects_thin_arm64_and_x86_64() {
        let tmp = TempDir::new().unwrap();
        let arm_p = tmp.path().join("arm64");
        let x86_p = tmp.path().join("x86_64");
        let arm_be_p = tmp.path().join("arm64_be");

        fs::write(&arm_p, thin64_le(CPU_TYPE_ARM64)).unwrap();
        fs::write(&x86_p, thin64_le(CPU_TYPE_X86_64)).unwrap();
        fs::write(&arm_be_p, thin64_be(CPU_TYPE_ARM64)).unwrap();

        assert_eq!(detect_macho_arch(&arm_p), AppArch::Arm64);
        assert_eq!(detect_macho_arch(&x86_p), AppArch::X86_64);
        assert_eq!(detect_macho_arch(&arm_be_p), AppArch::Arm64);
    }

    #[test]
    fn detects_universal_fat_and_fat64() {
        let tmp = TempDir::new().unwrap();
        let uni = tmp.path().join("uni");
        let uni_le = tmp.path().join("uni_le");
        let fat_arm = tmp.path().join("fat_arm");
        let fat_x86 = tmp.path().join("fat_x86");
        let uni64 = tmp.path().join("uni64");

        fs::write(&uni, fat_universal(&[CPU_TYPE_X86_64, CPU_TYPE_ARM64])).unwrap();
        fs::write(&uni_le, fat_universal_le(&[CPU_TYPE_ARM64, CPU_TYPE_X86_64])).unwrap();
        fs::write(&fat_arm, fat_universal(&[CPU_TYPE_ARM64])).unwrap();
        fs::write(&fat_x86, fat_universal(&[CPU_TYPE_X86_64])).unwrap();
        fs::write(&uni64, fat64_universal(&[CPU_TYPE_ARM64, CPU_TYPE_X86_64])).unwrap();

        assert_eq!(detect_macho_arch(&uni), AppArch::Universal);
        assert_eq!(detect_macho_arch(&uni_le), AppArch::Universal);
        assert_eq!(detect_macho_arch(&fat_arm), AppArch::Arm64);
        assert_eq!(detect_macho_arch(&fat_x86), AppArch::X86_64);
        assert_eq!(detect_macho_arch(&uni64), AppArch::Universal);
    }

    #[test]
    fn returns_unknown_for_garbage_short_or_missing_file() {
        let tmp = TempDir::new().unwrap();
        let garbage = tmp.path().join("garbage");
        let short = tmp.path().join("short");
        let missing = tmp.path().join("missing");

        fs::write(&garbage, b"#!/bin/sh\necho hello\n").unwrap();
        fs::write(&short, [0xCF, 0xFA, 0xED]).unwrap();

        assert_eq!(detect_macho_arch(&garbage), AppArch::Unknown);
        assert_eq!(detect_macho_arch(&short), AppArch::Unknown);
        assert_eq!(detect_macho_arch(&missing), AppArch::Unknown);
    }
}

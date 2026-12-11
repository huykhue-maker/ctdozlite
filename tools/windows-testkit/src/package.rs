//! Validate the staged app before executing it.

use sha2::{Digest, Sha256};
use std::collections::BTreeSet;
use std::fs::{self, File};
use std::io::{self, Read, Seek, SeekFrom};
use std::path::{Component, Path};

pub(crate) const APP: &str = "App/ctdozlite.exe";

pub(crate) fn hash(path: &Path) -> io::Result<String> {
    let mut file = File::open(path)?;
    let mut digest = Sha256::new();
    io::copy(&mut file, &mut digest)?;
    Ok(format!("{:x}", digest.finalize()))
}

fn amd64_pe(path: &Path) -> io::Result<bool> {
    let mut file = File::open(path)?;
    let mut dos = [0; 64];
    file.read_exact(&mut dos)?;
    if &dos[..2] != b"MZ" {
        return Ok(false);
    }
    let offset = u32::from_le_bytes(dos[60..64].try_into().unwrap());
    file.seek(SeekFrom::Start(offset.into()))?;
    let mut pe = [0; 26];
    file.read_exact(&mut pe)?;
    Ok(&pe[..6] == b"PE\0\0\x64\x86" && pe[24..] == [0x0b, 0x02])
}

pub(crate) fn verify(root: &Path) -> Result<String, &'static str> {
    let manifest =
        fs::read_to_string(root.join("SHA256SUMS.txt")).map_err(|_| "manifest_missing")?;
    let root = root
        .canonicalize()
        .map_err(|_| "package_path_unavailable")?;
    let mut seen = BTreeSet::new();
    let mut app_hash = None;
    for line in manifest.lines() {
        let (expected, name) = line.split_once("  ").ok_or("manifest_invalid")?;
        if expected.len() != 64
            || !expected.bytes().all(|b| b.is_ascii_hexdigit())
            || name.is_empty()
            || name.contains(['\\', ':'])
            || name
                .split('/')
                .any(|part| part.is_empty() || part == "." || part == "..")
            || Path::new(name)
                .components()
                .any(|part| !matches!(part, Component::Normal(_)))
            || !seen.insert(name.to_ascii_lowercase())
        {
            return Err("manifest_invalid");
        }
        let path = root
            .join(name)
            .canonicalize()
            .map_err(|_| "entry_missing")?;
        if !path.starts_with(&root) || !path.is_file() {
            return Err("entry_outside_package");
        }
        let actual = hash(&path).map_err(|_| "entry_unreadable")?;
        if !actual.eq_ignore_ascii_case(expected) {
            return Err("checksum_mismatch");
        }
        if name == APP {
            app_hash = Some(actual);
        }
        if (name == APP
            || (name.starts_with("TestKit/") && name.to_ascii_lowercase().ends_with(".exe"))
            || ((name.starts_with("App/") || name.starts_with("TestKit/"))
                && name.to_ascii_lowercase().ends_with(".dll")))
            && !amd64_pe(&path).unwrap_or(false)
        {
            return Err("not_pe_amd64");
        }
    }
    if !seen.contains("testkit/testkit.exe") {
        return Err("testkit_entry_missing");
    }
    for directory in ["App", "TestKit"] {
        for entry in fs::read_dir(root.join(directory)).map_err(|_| "runtime_directory_missing")? {
            let entry = entry.map_err(|_| "runtime_directory_unreadable")?;
            let name = entry.file_name().to_string_lossy().to_ascii_lowercase();
            if name.ends_with(".dll")
                && !seen.contains(&format!("{}/{name}", directory.to_ascii_lowercase()))
            {
                return Err("unlisted_runtime_dll");
            }
        }
    }
    app_hash.ok_or("app_entry_missing")
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn rejects_parent_segments_before_opening_files() {
        let dir = std::env::temp_dir().join(format!("testkit-manifest-{}", std::process::id()));
        fs::create_dir_all(&dir).unwrap();
        fs::write(
            dir.join("SHA256SUMS.txt"),
            format!("{}  ../file\n", "a".repeat(64)),
        )
        .unwrap();
        assert_eq!(verify(&dir), Err("manifest_invalid"));
        fs::remove_dir_all(dir).unwrap();
    }
}

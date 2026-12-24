//! Updates on Windows (see `update.rs` for the checks every system shares).
//!
//! The release build reads the Windows release's feed: the newest version, its installer
//! (`Nimbra-Setup-<version>.exe` on Nimbra's GitHub releases), the installer's SHA-256, and
//! Nimbra's Ed25519 signature of that version and checksum. The installer is not signed by
//! Microsoft yet, so the signature is what says it is Nimbra's: the key that makes it is
//! kept only as a GitHub secret, and the one that checks it is built in (`KEY`). An
//! installer that fails either check is never kept, and never run.
//!
//! A checked installer waits in `%LOCALAPPDATA%\Nimbra\Cache\update`, with the version it
//! is. Once Nimbra quits it runs there quietly (`/VERYSILENT`), replacing nimbra.exe, and
//! opens the new Nimbra when the person asked for a restart (`/RELAUNCH=1`, see
//! `windows/installer.iss`). Nimbra downloads it itself, so it carries no mark of the web
//! and Windows does not stop it as a file from a browser.
//!
//! A portable copy (`folders::is_portable`) has no installer: it reads the same feed's
//! `portable` entry, the release's `Nimbra-Portable-<version>.zip`, which must match its
//! SHA-256 and carry Nimbra's signature of a text of its own (`portable_signed_text`). The
//! checked zip's nimbra.exe and nimbra-mcp.exe wait in `<copy>\Cache\update`. Once Nimbra
//! quits they take the old ones' place (`swap`): a running program can be renamed, not
//! replaced, so each old one is set aside as `<name>.old`, removed at the next start
//! (`remove_replaced`), and a step that fails puts every old one back. A copy asked to
//! restart starts the new nimbra.exe, which waits for this one to end (`wait_for_previous`).

use std::io::Read as _;
use std::os::windows::process::CommandExt as _;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

use anyhow::{Context, Result, anyhow, bail};

use super::{Manifest, Reporter, download, newer, signed_with, work_dir};

/// Nimbra's update key (in `update.rs`, shared with the Linux tarball; tests check it directly).
#[cfg(test)]
use super::UPDATE_KEY as KEY;

/// The checked installer, and the file with its version, in the update folder.
const INSTALLER: &str = "Nimbra-Setup.exe";
const VERSION: &str = "version";

/// The installer's own uninstaller, next to nimbra.exe only in a copy it installed.
const UNINSTALLER: &str = "unins000.exe";

/// A portable copy's programs, as the release's zip has them and as they wait in the update
/// folder: the app, and the assistants' helper beside it.
const APP: &str = "nimbra.exe";
const HELPER: &str = "nimbra-mcp.exe";

/// What a new Nimbra, started by the one it replaced, finds the old one's process id in, to
/// wait for it to end before it starts (`wait_for_previous`).
const UPDATED_FROM: &str = "NIMBRA_UPDATED_FROM";

/// Its own process, not tied to this one or its console: it outlives Nimbra.
const DETACHED_PROCESS: u32 = 0x0000_0008;
const CREATE_NEW_PROCESS_GROUP: u32 = 0x0000_0200;

/// How this Nimbra was put on the PC, which says how it updates.
#[derive(Debug, Clone, Copy, PartialEq)]
enum Install {
    /// By the installer: the next installer replaces it.
    Installer,
    /// A portable copy: it replaces its own programs.
    Portable,
}

/// How the Nimbra at `exe` was put there, if it updates at all. An installed copy is the
/// installer's even with `NIMBRA_HOME` set: the installer still owns its folder.
fn install_of(exe: &Path) -> Option<Install> {
    if exe.parent()?.join(UNINSTALLER).is_file() {
        return Some(Install::Installer);
    }
    crate::folders::is_portable().then_some(Install::Portable)
}

/// Whether the Nimbra at `install` is a portable copy, which updates from the zip.
pub(super) fn portable(install: &Path) -> bool {
    install_of(install) == Some(Install::Portable)
}

/// What the release signs: the version and the installer's checksum, so a genuine
/// installer can't be passed off as another version (an older one as the newest).
fn signed_text(version: &str, sha256: &str) -> String {
    format!(
        "nimbra-windows-update\nversion={version}\nsha256={}\n",
        sha256.to_ascii_lowercase()
    )
}

/// What the release signs for the portable zip: as for the installer, under a name of its
/// own, so the installer's signature never passes for the zip's, nor the zip's for the
/// installer's.
fn portable_signed_text(version: &str, sha256: &str) -> String {
    format!(
        "nimbra-windows-portable\nversion={version}\nsha256={}\n",
        sha256.to_ascii_lowercase()
    )
}

/// Whether `signature` (base64) is Nimbra's for this version and checksum.
fn signed_by_nimbra(key: &[u8; 32], version: &str, sha256: &str, signature: &str) -> bool {
    signed_with(key, &signed_text(version, sha256), signature)
}

/// The nimbra.exe this process runs from, when it updates itself: a copy the installer put
/// there, or a portable copy (not one run from a build folder or a download).
pub fn bundle() -> Option<PathBuf> {
    let exe = std::env::current_exe().ok()?.canonicalize().ok()?;
    install_of(&exe).map(|_| exe)
}

/// The version waiting in the update folder, if one is and it is newer than this one: the
/// installer, or a portable copy's two programs. One that is not (it has been installed) is
/// cleared away.
pub fn staged() -> Option<String> {
    let work = work_dir()?;
    let version = std::fs::read_to_string(work.join(VERSION)).ok()?;
    let version = version.trim();
    let whole = if bundle().is_some_and(|exe| portable(&exe)) {
        [APP, HELPER].iter().all(|name| work.join(name).is_file())
    } else {
        work.join(INSTALLER).is_file()
    };
    if newer(version, env!("CARGO_PKG_VERSION")) && whole {
        return Some(version.to_string());
    }
    let _ = std::fs::remove_dir_all(&work);
    None
}

/// Downloads the installer into `work` and keeps it only if it is the one Nimbra released
/// for this version; for a portable copy, the zip (`fetch_portable`).
pub(super) fn fetch_and_unpack(
    agent: &ureq::Agent,
    manifest: &Manifest,
    work: &Path,
    reporter: &Reporter,
) -> Result<()> {
    if bundle().is_some_and(|exe| portable(&exe)) {
        return fetch_portable(agent, manifest, work, reporter);
    }
    if manifest.signature.is_empty() {
        bail!("{}", t!("system-update-error-not-signed"));
    }
    let bytes = download(agent, manifest, reporter)?;
    let key = super::active_update_key();
    if !signed_by_nimbra(
        &key,
        &manifest.version,
        &manifest.sha256,
        &manifest.signature,
    ) {
        bail!("{}", t!("system-update-error-not-signed"));
    }
    std::fs::write(work.join(INSTALLER), &bytes)
        .with_context(|| t!("system-update-error-saving"))?;
    // Last, so a half-saved update is never taken for a ready one.
    std::fs::write(work.join(VERSION), &manifest.version)
        .with_context(|| t!("system-update-error-saving"))?;
    Ok(())
}

/// Downloads the portable zip into `work` (`manifest` is the feed's `portable` entry, as
/// `Manifest::for_portable` makes it), and keeps its two programs only if it is the zip
/// Nimbra released for this version.
fn fetch_portable(
    agent: &ureq::Agent,
    manifest: &Manifest,
    work: &Path,
    reporter: &Reporter,
) -> Result<()> {
    let version = &manifest.version;
    if !manifest
        .url
        .ends_with(&format!("/v{version}/Nimbra-Portable-{version}.zip"))
    {
        bail!("{}", t!("system-update-error-not-ours"));
    }
    let text = portable_signed_text(version, &manifest.sha256);
    let key = super::active_update_key();
    if !signed_with(&key, &text, &manifest.signature) {
        bail!("{}", t!("system-update-error-not-signed"));
    }
    // Checked against the size and checksum the signature covers.
    let zip = download(agent, manifest, reporter)?;
    for name in [APP, HELPER] {
        let program =
            unzip(&zip, name).ok_or_else(|| anyhow!("{}", t!("system-update-error-damaged")))?;
        std::fs::write(work.join(name), program)
            .with_context(|| t!("system-update-error-saving"))?;
    }
    // Last, so a half-saved update is never taken for a ready one.
    std::fs::write(work.join(VERSION), version)
        .with_context(|| t!("system-update-error-saving"))?;
    Ok(())
}

/// The file `name` at the top of the zip archive `zip`, stored or deflated (as the release
/// makes it), when it is there whole: its size and CRC-32 as the archive's directory says.
/// No more than a zip's directory is read: no ZIP64 (Nimbra is far from 4 GB), no
/// encryption.
fn unzip(zip: &[u8], name: &str) -> Option<Vec<u8>> {
    const END: u32 = 0x0605_4b50;
    const ENTRY: u32 = 0x0201_4b50;
    const LOCAL: u32 = 0x0403_4b50;
    let u16_at = |at: usize| -> Option<usize> {
        let bytes = zip.get(at..at.checked_add(2)?)?;
        Some(usize::from(u16::from_le_bytes([bytes[0], bytes[1]])))
    };
    let u32_at = |at: usize| -> Option<u32> {
        let bytes = zip.get(at..at.checked_add(4)?)?;
        Some(u32::from_le_bytes([bytes[0], bytes[1], bytes[2], bytes[3]]))
    };
    // The directory's end: its 22 bytes, then at most a 64 KB comment.
    let last = zip.len().checked_sub(22)?;
    let end = (last.saturating_sub(0xFFFF)..=last)
        .rev()
        .find(|&at| u32_at(at) == Some(END))?;
    let entries = u16_at(end + 10)?;
    let mut at = u32_at(end + 16)? as usize;
    for _ in 0..entries {
        if u32_at(at)? != ENTRY {
            return None;
        }
        let method = u16_at(at + 10)?;
        let crc = u32_at(at + 16)?;
        let packed = u32_at(at + 20)? as usize;
        let size = u32_at(at + 24)? as usize;
        let name_len = u16_at(at + 28)?;
        let skip = u16_at(at + 30)? + u16_at(at + 32)?;
        let local = u32_at(at + 42)? as usize;
        let entry = zip.get(at + 46..at + 46 + name_len)?;
        at += 46 + name_len + skip;
        if entry != name.as_bytes() {
            continue;
        }
        if u32_at(local)? != LOCAL {
            return None;
        }
        let start = local + 30 + u16_at(local + 26)? + u16_at(local + 28)?;
        let data = zip.get(start..start.checked_add(packed)?)?;
        let bytes = match method {
            0 => data.to_vec(),
            8 => {
                let mut out = Vec::with_capacity(size);
                flate2::read::DeflateDecoder::new(data)
                    .take(size as u64 + 1)
                    .read_to_end(&mut out)
                    .ok()?;
                out
            }
            _ => return None,
        };
        let mut sum = flate2::Crc::new();
        sum.update(&bytes);
        return (bytes.len() == size && sum.sum() == crc).then_some(bytes);
    }
    None
}

/// Puts the waiting update in place once this process has quit, and opens the new Nimbra
/// again if `relaunch`: the installer replaces an installed copy (it closes what is left of
/// this one); a portable copy's programs are swapped here (`swap`), as this process ends.
/// Does nothing when no update is waiting.
pub fn install_on_quit(relaunch: bool) {
    if staged().is_none() {
        return;
    }
    let Some(work) = work_dir() else {
        return;
    };
    match bundle() {
        Some(exe) if portable(&exe) => {
            // The path this process was started by, read before its program is renamed
            // (not a `\\?\` one from `canonicalize`): the new program is there after.
            let started_as = std::env::current_exe().ok();
            if let Err(error) = replace_portable(&work, &exe) {
                // The old programs are back in place: tried again at the next quit.
                eprintln!("nimbra: the update was not put in place: {error}");
            }
            if let (true, Some(program)) = (relaunch, started_as) {
                start_after_this(&program);
            }
        }
        _ => {
            let _ = run_installer(&work.join(INSTALLER), relaunch);
        }
    }
}

/// A portable copy's waiting programs, in the place of the ones at `exe` and beside it.
fn replace_portable(work: &Path, exe: &Path) -> std::io::Result<()> {
    let folder = exe
        .parent()
        .ok_or_else(|| std::io::Error::other("no folder"))?;
    let pairs = [
        (work.join(APP), exe.to_path_buf()),
        (work.join(HELPER), folder.join(HELPER)),
    ];
    swap(&mut Disk, &pairs)?;
    // In place: nothing waits any more.
    let _ = std::fs::remove_dir_all(work);
    Ok(())
}

/// Starts `program` (the new nimbra.exe, or the old one when the update could not go in),
/// to begin once this process has ended (`wait_for_previous`): while this one runs, a
/// second Nimbra only hands over to it (`one_instance`).
fn start_after_this(program: &Path) {
    let _ = Command::new(program)
        .env(UPDATED_FROM, std::process::id().to_string())
        .creation_flags(DETACHED_PROCESS | CREATE_NEW_PROCESS_GROUP)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn();
}

/// Started by the Nimbra it replaced (`start_after_this`): waits for that one to end, up to
/// half a minute, so this one is the only Nimbra once it goes on. Call it first in `main`,
/// before any other thread exists.
pub fn wait_for_previous() {
    use windows::Win32::Foundation::CloseHandle;
    use windows::Win32::System::Threading::{
        OpenProcess, PROCESS_SYNCHRONIZE, WaitForSingleObject,
    };
    let Some(pid) = std::env::var(UPDATED_FROM)
        .ok()
        .and_then(|pid| pid.parse::<u32>().ok())
    else {
        return;
    };
    // Not handed on to what this Nimbra starts.
    // SAFETY: first thing in main, before any other thread exists.
    unsafe { std::env::remove_var(UPDATED_FROM) };
    // SAFETY: a handle opened here, waited on, and closed once.
    unsafe {
        if let Ok(process) = OpenProcess(PROCESS_SYNCHRONIZE, false, pid) {
            let _ = WaitForSingleObject(process, 30_000);
            let _ = CloseHandle(process);
        }
    }
}

/// Removes the programs an update set aside beside this one (`swap`), now that they no
/// longer run. A portable copy's only; one still running (an assistant's helper) waits for
/// the next start.
pub fn remove_replaced() {
    if !crate::folders::is_portable() {
        return;
    }
    let Ok(exe) = std::env::current_exe() else {
        return;
    };
    let (Some(folder), Some(name)) = (exe.parent(), exe.file_name().and_then(|n| n.to_str()))
    else {
        return;
    };
    let Ok(entries) = std::fs::read_dir(folder) else {
        return;
    };
    for entry in entries.flatten() {
        if entry
            .file_name()
            .to_str()
            .is_some_and(|file| set_aside(file, &[name, HELPER]))
        {
            let _ = std::fs::remove_file(entry.path());
        }
    }
}

/// Whether `file` is one of `programs` as an update set it aside (`aside`):
/// `<program>.old`, or `<program>.<n>.old`.
fn set_aside(file: &str, programs: &[&str]) -> bool {
    programs.iter().any(|program| {
        file.strip_prefix(program)
            .and_then(|rest| rest.strip_suffix(".old"))
            .is_some_and(|middle| {
                middle.is_empty()
                    || middle
                        .strip_prefix('.')
                        .is_some_and(|n| !n.is_empty() && n.chars().all(|c| c.is_ascii_digit()))
            })
    })
}

/// What `swap` does to files, so a test can make any step fail.
trait Files {
    fn exists(&self, path: &Path) -> bool;
    fn copy(&mut self, from: &Path, to: &Path) -> std::io::Result<()>;
    /// Replaces `to` when it is there, as Windows' rename does (`MoveFileEx`).
    fn rename(&mut self, from: &Path, to: &Path) -> std::io::Result<()>;
    fn remove(&mut self, path: &Path) -> std::io::Result<()>;
}

/// The disk's own.
struct Disk;

impl Files for Disk {
    fn exists(&self, path: &Path) -> bool {
        path.exists()
    }
    fn copy(&mut self, from: &Path, to: &Path) -> std::io::Result<()> {
        std::fs::copy(from, to).map(drop)
    }
    fn rename(&mut self, from: &Path, to: &Path) -> std::io::Result<()> {
        std::fs::rename(from, to)
    }
    fn remove(&mut self, path: &Path) -> std::io::Result<()> {
        std::fs::remove_file(path)
    }
}

/// `path` with `suffix` after its name: `nimbra.exe` and `.new`, `nimbra.exe.new`.
fn suffixed(path: &Path, suffix: &str) -> PathBuf {
    let mut name = path.as_os_str().to_owned();
    name.push(suffix);
    PathBuf::from(name)
}

/// Puts each new program in the place of its target (`(new, target)`), all or none. Each is
/// first copied beside its target (`<target>.new`, so a new program in another drive's
/// folder arrives whole), and nothing else is touched until all are there. Then each target
/// is set aside (`aside`: a running program can be renamed, not removed or written over)
/// and its new one renamed in. A step that fails puts back every program it had moved and
/// removes the copies, leaving the folder as it was.
fn swap(files: &mut impl Files, pairs: &[(PathBuf, PathBuf)]) -> std::io::Result<()> {
    for (at, (new, target)) in pairs.iter().enumerate() {
        if let Err(error) = files.copy(new, &suffixed(target, ".new")) {
            for (_, target) in &pairs[..=at] {
                let _ = files.remove(&suffixed(target, ".new"));
            }
            return Err(error);
        }
    }
    let mut done: Vec<(&Path, Option<PathBuf>)> = Vec::new();
    for (_, target) in pairs {
        match put_in(files, target) {
            Ok(old) => done.push((target.as_path(), old)),
            Err(error) => {
                for (target, old) in done.into_iter().rev() {
                    let _ = match old {
                        Some(old) => files.rename(&old, target),
                        None => files.remove(target),
                    };
                }
                for (_, target) in pairs {
                    let _ = files.remove(&suffixed(target, ".new"));
                }
                return Err(error);
            }
        }
    }
    Ok(())
}

/// Sets `target` aside, when it is there, and renames its new copy (`<target>.new`) in; puts
/// it back when the new one can't go in. Returns the name it was set aside under.
fn put_in(files: &mut impl Files, target: &Path) -> std::io::Result<Option<PathBuf>> {
    let old = if files.exists(target) {
        let old = aside(files, target)?;
        files.rename(target, &old)?;
        Some(old)
    } else {
        None
    };
    if let Err(error) = files.rename(&suffixed(target, ".new"), target) {
        if let Some(old) = &old {
            let _ = files.rename(old, target);
        }
        return Err(error);
    }
    Ok(old)
}

/// A free name to set `target` aside under: `<target>.old`, or when an earlier one is still
/// there and can't be removed (it still runs, as an assistant's helper may for weeks),
/// `<target>.1.old` and on.
fn aside(files: &mut impl Files, target: &Path) -> std::io::Result<PathBuf> {
    for n in 0..10 {
        let old = if n == 0 {
            suffixed(target, ".old")
        } else {
            suffixed(target, &format!(".{n}.old"))
        };
        if !files.exists(&old) || files.remove(&old).is_ok() {
            return Ok(old);
        }
    }
    Err(std::io::Error::other(
        "no name to set the old program aside",
    ))
}

fn run_installer(installer: &Path, relaunch: bool) -> Result<()> {
    let mut command = Command::new(installer);
    command
        .args([
            "/VERYSILENT",
            "/SUPPRESSMSGBOXES",
            "/NORESTART",
            "/CLOSEAPPLICATIONS",
        ])
        .creation_flags(DETACHED_PROCESS | CREATE_NEW_PROCESS_GROUP)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null());
    if relaunch {
        command.arg("/RELAUNCH=1");
    }
    command
        .spawn()
        .map(drop)
        .map_err(|e| anyhow!("starting the installer: {e}"))
}

#[cfg(test)]
mod tests {
    use super::*;
    use aws_lc_rs::signature::{Ed25519KeyPair, KeyPair as _};
    use base64::Engine as _;

    const SHA: &str = "d0d8030a50fa031a48be09b83a7d431be96e9d6581c54e85a04cc4da604fc81a";

    fn sign(key: &Ed25519KeyPair, version: &str, sha: &str) -> String {
        let signature = key.sign(signed_text(version, sha).as_bytes());
        base64::engine::general_purpose::STANDARD.encode(signature)
    }

    #[test]
    fn only_nimbras_signature_for_this_version_and_file_is_taken() {
        let ours = Ed25519KeyPair::from_seed_unchecked(&[7; 32]).unwrap();
        let public = <[u8; 32]>::try_from(ours.public_key().as_ref()).unwrap();
        let good = sign(&ours, "0.1.27", SHA);
        assert!(signed_by_nimbra(&public, "0.1.27", SHA, &good));
        // The same signature for another version, or another file.
        assert!(!signed_by_nimbra(&public, "0.1.28", SHA, &good));
        let other_file = SHA.replace('d', "e");
        assert!(!signed_by_nimbra(&public, "0.1.27", &other_file, &good));
        // Someone else's key.
        let theirs = Ed25519KeyPair::from_seed_unchecked(&[9; 32]).unwrap();
        assert!(!signed_by_nimbra(
            &public,
            "0.1.27",
            SHA,
            &sign(&theirs, "0.1.27", SHA)
        ));
        // Not a signature at all.
        assert!(!signed_by_nimbra(&public, "0.1.27", SHA, ""));
        assert!(!signed_by_nimbra(&public, "0.1.27", SHA, "not base64!"));
    }

    #[test]
    fn the_checksum_is_signed_in_lowercase() {
        assert_eq!(
            signed_text("0.1.27", &SHA.to_ascii_uppercase()),
            signed_text("0.1.27", SHA)
        );
    }

    #[test]
    fn a_release_signature_checks_with_the_built_in_key() {
        // Made as the release workflow makes them (`openssl pkeyutl -sign -rawin`), with
        // the real key, for version 0.0.0 of a file with checksum SHA.
        let release = "NKHfY8PSAb+PaNjlTMFzkL6foO6e5QmFXdDqN91ZfZ6uRCt53yTs6SAMASQqepzFQhtTpnGqTid0ZwM3nC4fCQ==";
        assert!(signed_by_nimbra(&KEY, "0.0.0", SHA, release));
        assert!(!signed_by_nimbra(&KEY, "0.0.1", SHA, release));
    }

    #[test]
    fn the_portable_zip_is_signed_apart_from_the_installer() {
        use base64::Engine as _;
        let b64 = base64::engine::general_purpose::STANDARD;
        // What the release workflow signs for the zip.
        assert_eq!(
            portable_signed_text("0.2.0", &SHA.to_ascii_uppercase()),
            format!("nimbra-windows-portable\nversion=0.2.0\nsha256={SHA}\n")
        );
        let ours = Ed25519KeyPair::from_seed_unchecked(&[7; 32]).unwrap();
        let public = <[u8; 32]>::try_from(ours.public_key().as_ref()).unwrap();
        let zip = b64.encode(ours.sign(portable_signed_text("0.2.0", SHA).as_bytes()));
        assert!(signed_with(
            &public,
            &portable_signed_text("0.2.0", SHA),
            &zip
        ));
        // Not for another version.
        assert!(!signed_with(
            &public,
            &portable_signed_text("0.2.1", SHA),
            &zip
        ));
        // Neither passes for the other.
        assert!(!signed_by_nimbra(&public, "0.2.0", SHA, &zip));
        let installer = sign(&ours, "0.2.0", SHA);
        assert!(!signed_with(
            &public,
            &portable_signed_text("0.2.0", SHA),
            &installer
        ));
    }

    /// A zip of `files` (name, bytes, whether deflated), as the release makes one.
    fn zip_of(files: &[(&str, &[u8], bool)]) -> Vec<u8> {
        use std::io::Write as _;
        let mut zip = Vec::new();
        let mut directory = Vec::new();
        for &(name, bytes, deflated) in files {
            let packed = if deflated {
                let mut encoder =
                    flate2::write::DeflateEncoder::new(Vec::new(), flate2::Compression::default());
                encoder.write_all(bytes).unwrap();
                encoder.finish().unwrap()
            } else {
                bytes.to_vec()
            };
            let mut crc = flate2::Crc::new();
            crc.update(bytes);
            let method: u16 = if deflated { 8 } else { 0 };
            // From the method to the extra field's length: the same in both headers.
            let mut shared = Vec::new();
            shared.extend(method.to_le_bytes());
            shared.extend([0u8; 4]);
            shared.extend(crc.sum().to_le_bytes());
            shared.extend((packed.len() as u32).to_le_bytes());
            shared.extend((bytes.len() as u32).to_le_bytes());
            shared.extend((name.len() as u16).to_le_bytes());
            shared.extend(0u16.to_le_bytes());
            let offset = zip.len() as u32;
            zip.extend(0x0403_4b50u32.to_le_bytes());
            zip.extend(20u16.to_le_bytes());
            zip.extend(0u16.to_le_bytes());
            zip.extend(&shared);
            zip.extend(name.as_bytes());
            zip.extend(&packed);
            directory.extend(0x0201_4b50u32.to_le_bytes());
            directory.extend(20u16.to_le_bytes());
            directory.extend(20u16.to_le_bytes());
            directory.extend(0u16.to_le_bytes());
            directory.extend(&shared);
            // Comment, disk, internal and external attributes, and where its header is.
            directory.extend(0u16.to_le_bytes());
            directory.extend(0u16.to_le_bytes());
            directory.extend(0u16.to_le_bytes());
            directory.extend(0u32.to_le_bytes());
            directory.extend(offset.to_le_bytes());
            directory.extend(name.as_bytes());
        }
        let at = zip.len() as u32;
        let count = files.len() as u16;
        zip.extend(&directory);
        zip.extend(0x0605_4b50u32.to_le_bytes());
        zip.extend([0u8; 4]);
        zip.extend(count.to_le_bytes());
        zip.extend(count.to_le_bytes());
        zip.extend((directory.len() as u32).to_le_bytes());
        zip.extend(at.to_le_bytes());
        zip.extend(0u16.to_le_bytes());
        zip
    }

    #[test]
    fn each_program_comes_out_of_the_zip_whole() {
        let app = b"MZ the app".repeat(100);
        let helper = b"MZ the helper".to_vec();
        let zip = zip_of(&[
            ("portable", &b""[..], false),
            (APP, app.as_slice(), true),
            (HELPER, helper.as_slice(), false),
        ]);
        assert_eq!(unzip(&zip, APP), Some(app.clone()));
        assert_eq!(unzip(&zip, HELPER), Some(helper));
        assert_eq!(unzip(&zip, "portable"), Some(Vec::new()));
        assert_eq!(unzip(&zip, "other.exe"), None);
        // Only at the zip's top.
        let nested = zip_of(&[("Nimbra/nimbra.exe", app.as_slice(), true)]);
        assert_eq!(unzip(&nested, APP), None);
    }

    #[test]
    fn a_changed_or_cut_zip_gives_nothing() {
        let app = b"MZ the app".repeat(100);
        let zip = zip_of(&[(APP, app.as_slice(), false)]);
        // The program's first byte (after its 30-byte header and its name) changed: its
        // CRC-32 no longer matches.
        let mut changed = zip.clone();
        changed[30 + APP.len()] ^= 1;
        assert_eq!(unzip(&changed, APP), None);
        for len in [0, 10, zip.len() / 2, zip.len() - 1] {
            assert_eq!(unzip(&zip[..len], APP), None, "{len}");
        }
    }

    use std::collections::{HashMap, HashSet};

    /// Files in memory. A program that runs can be renamed, not removed or written over, as
    /// on Windows; `fail` makes the next copy or rename to that path fail, once.
    #[derive(Default)]
    struct Fake {
        files: HashMap<PathBuf, &'static str>,
        running: HashSet<PathBuf>,
        fail: Option<PathBuf>,
    }

    impl Fake {
        fn at(&self, path: &str) -> Option<&'static str> {
            self.files.get(Path::new(path)).copied()
        }

        fn failing(&mut self, to: &Path) -> std::io::Result<()> {
            if self.fail.as_deref() == Some(to) {
                self.fail = None;
                return Err(std::io::Error::other("failed"));
            }
            if self.running.contains(to) {
                return Err(std::io::ErrorKind::PermissionDenied.into());
            }
            Ok(())
        }
    }

    impl Files for Fake {
        fn exists(&self, path: &Path) -> bool {
            self.files.contains_key(path)
        }
        fn copy(&mut self, from: &Path, to: &Path) -> std::io::Result<()> {
            self.failing(to)?;
            let bytes = *self.files.get(from).ok_or(std::io::ErrorKind::NotFound)?;
            self.files.insert(to.to_path_buf(), bytes);
            Ok(())
        }
        fn rename(&mut self, from: &Path, to: &Path) -> std::io::Result<()> {
            self.failing(to)?;
            let bytes = self
                .files
                .remove(from)
                .ok_or(std::io::ErrorKind::NotFound)?;
            self.files.insert(to.to_path_buf(), bytes);
            if self.running.remove(from) {
                self.running.insert(to.to_path_buf());
            }
            Ok(())
        }
        fn remove(&mut self, path: &Path) -> std::io::Result<()> {
            if self.running.contains(path) {
                return Err(std::io::ErrorKind::PermissionDenied.into());
            }
            self.files
                .remove(path)
                .map(drop)
                .ok_or_else(|| std::io::ErrorKind::NotFound.into())
        }
    }

    /// The two programs waiting in the update folder, and the ones they replace.
    fn pairs() -> [(PathBuf, PathBuf); 2] {
        [
            ("work/nimbra.exe".into(), "copy/nimbra.exe".into()),
            ("work/nimbra-mcp.exe".into(), "copy/nimbra-mcp.exe".into()),
        ]
    }

    /// A portable copy with an update waiting, its nimbra.exe running.
    fn running_copy() -> Fake {
        let mut fake = Fake::default();
        for (path, bytes) in [
            ("work/nimbra.exe", "new app"),
            ("work/nimbra-mcp.exe", "new helper"),
            ("copy/nimbra.exe", "old app"),
            ("copy/nimbra-mcp.exe", "old helper"),
        ] {
            fake.files.insert(path.into(), bytes);
        }
        fake.running.insert("copy/nimbra.exe".into());
        fake
    }

    /// The copy's folder as it was before the update: nothing moved, nothing left over.
    fn as_before(fake: &Fake) {
        assert_eq!(fake.at("copy/nimbra.exe"), Some("old app"));
        assert_eq!(fake.at("copy/nimbra-mcp.exe"), Some("old helper"));
        for left in [".new", ".old"] {
            for program in [APP, HELPER] {
                assert_eq!(fake.at(&format!("copy/{program}{left}")), None);
            }
        }
        assert!(fake.running.contains(Path::new("copy/nimbra.exe")));
    }

    #[test]
    fn an_update_takes_both_programs_places_and_sets_the_old_ones_aside() {
        let mut fake = running_copy();
        swap(&mut fake, &pairs()).unwrap();
        assert_eq!(fake.at("copy/nimbra.exe"), Some("new app"));
        assert_eq!(fake.at("copy/nimbra-mcp.exe"), Some("new helper"));
        assert_eq!(fake.at("copy/nimbra.exe.old"), Some("old app"));
        assert_eq!(fake.at("copy/nimbra-mcp.exe.old"), Some("old helper"));
        assert!(fake.running.contains(Path::new("copy/nimbra.exe.old")));
        assert_eq!(fake.at("copy/nimbra.exe.new"), None);
        assert_eq!(fake.at("copy/nimbra-mcp.exe.new"), None);
    }

    #[test]
    fn a_copy_that_fails_leaves_the_folder_as_it_was() {
        let mut fake = running_copy();
        fake.fail = Some("copy/nimbra-mcp.exe.new".into());
        assert!(swap(&mut fake, &pairs()).is_err());
        as_before(&fake);
    }

    #[test]
    fn a_program_that_cant_go_in_puts_every_old_one_back() {
        // The helper's: the app is already in by then.
        let mut fake = running_copy();
        fake.fail = Some("copy/nimbra-mcp.exe".into());
        assert!(swap(&mut fake, &pairs()).is_err());
        as_before(&fake);
        // The app's own.
        let mut fake = running_copy();
        fake.fail = Some("copy/nimbra.exe".into());
        assert!(swap(&mut fake, &pairs()).is_err());
        as_before(&fake);
    }

    #[test]
    fn a_helper_the_copy_lacked_is_added() {
        let mut fake = running_copy();
        fake.files.remove(Path::new("copy/nimbra-mcp.exe"));
        swap(&mut fake, &pairs()).unwrap();
        assert_eq!(fake.at("copy/nimbra-mcp.exe"), Some("new helper"));
        assert_eq!(fake.at("copy/nimbra-mcp.exe.old"), None);
    }

    #[test]
    fn an_old_helper_still_running_is_left_and_the_next_set_aside_beside_it() {
        let mut fake = running_copy();
        fake.files
            .insert("copy/nimbra-mcp.exe.old".into(), "older helper");
        fake.running.insert("copy/nimbra-mcp.exe.old".into());
        swap(&mut fake, &pairs()).unwrap();
        assert_eq!(fake.at("copy/nimbra-mcp.exe"), Some("new helper"));
        assert_eq!(fake.at("copy/nimbra-mcp.exe.old"), Some("older helper"));
        assert_eq!(fake.at("copy/nimbra-mcp.exe.1.old"), Some("old helper"));
    }

    #[test]
    fn only_programs_an_update_set_aside_are_removed_at_start() {
        let programs = [APP, HELPER];
        for file in [
            "nimbra.exe.old",
            "nimbra.exe.3.old",
            "nimbra-mcp.exe.old",
            "nimbra-mcp.exe.12.old",
        ] {
            assert!(set_aside(file, &programs), "{file}");
        }
        for file in [
            "nimbra.exe",
            "nimbra.exe.new",
            "nimbra.exe.x.old",
            "nimbra.exe..old",
            "nimbra.exe.oldish",
            "other.exe.old",
            "portable",
        ] {
            assert!(!set_aside(file, &programs), "{file}");
        }
    }
}

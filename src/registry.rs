//! What the program remembers: three values of its own and its place among the
//! programs that start together with Windows.

use crate::words::Language;
use windows::core::HSTRING;
use windows::Win32::System::Registry::*;

const OURS: &str = r"Software\SYNQ";
const RUN: &str = r"Software\Microsoft\Windows\CurrentVersion\Run";
/// Here Windows notes what was switched off in the Task Manager.
const APPROVED: &str = r"Software\Microsoft\Windows\CurrentVersion\Explorer\StartupApproved\Run";
const NAME: &str = "SYNQ";

fn read<const N: usize>(root: HKEY, key: &str, name: &str, kind: REG_ROUTINE_FLAGS) -> Option<([u8; N], usize)> {
    let mut data = [0u8; N];
    let mut size = N as u32;
    let done = unsafe {
        RegGetValueW(root, &HSTRING::from(key), &HSTRING::from(name), kind, None, Some(data.as_mut_ptr().cast()), Some(&mut size))
    };
    done.is_ok().then_some((data, size as usize))
}

fn read_text(root: HKEY, key: &str, name: &str) -> Option<String> {
    let (data, size) = read::<1024>(root, key, name, RRF_RT_REG_SZ)?;
    let wide: Vec<u16> = data[..size].chunks_exact(2).map(|b| u16::from_le_bytes([b[0], b[1]])).take_while(|c| *c != 0).collect();
    Some(String::from_utf16_lossy(&wide))
}

fn read_number(root: HKEY, key: &str, name: &str) -> Option<u32> {
    read::<4>(root, key, name, RRF_RT_REG_DWORD).map(|(data, _)| u32::from_le_bytes(data))
}

fn write(key: &str, name: &str, kind: REG_VALUE_TYPE, data: &[u8]) {
    let done = unsafe {
        RegSetKeyValueW(HKEY_CURRENT_USER, &HSTRING::from(key), &HSTRING::from(name), kind.0, Some(data.as_ptr().cast()), data.len() as u32)
    };
    if done.is_err() {
        crate::note!("registry: {name} not written: {done:?}");
    }
}

fn write_text(key: &str, name: &str, text: &str) {
    let data: Vec<u8> = text.encode_utf16().chain([0]).flat_map(u16::to_le_bytes).collect();
    write(key, name, REG_SZ, &data);
}

fn erase(key: &str, name: &str) {
    let _ = unsafe { RegDeleteKeyValueW(HKEY_CURRENT_USER, &HSTRING::from(key), &HSTRING::from(name)) };
}

// -------------------------------------------------------------------- the language

/// Here every program of the family finds the language chosen in its installer.
const FAMILY: &str = r"Software\Gamer Centre\SYNQ";

/// Before there was a choice everything was said in Ukrainian, and whoever has
/// updated without being asked goes on hearing it.
pub fn language() -> Language {
    let before = || ["Last", "Sieve"].iter().any(|name| read_text(HKEY_CURRENT_USER, OURS, name).is_some());
    let chosen = read_text(HKEY_CURRENT_USER, FAMILY, "Language").and_then(|code| Language::known(&code));
    chosen.unwrap_or_else(|| if before() { Language::Uk } else { Language::En })
}

pub fn set_language(language: Language) {
    write_text(FAMILY, "Language", language.code());
}

// -------------------------------------------------------------------- our own

pub fn auto() -> bool {
    read_number(HKEY_CURRENT_USER, OURS, "Auto") != Some(0)
}

pub fn set_auto(on: bool) {
    write(OURS, "Auto", REG_DWORD, &(on as u32).to_le_bytes());
}

/// Whether this Windows has once picked AirPods out of everything on the air itself.
pub fn sieve() -> bool {
    read_text(HKEY_CURRENT_USER, OURS, "Sieve").is_some_and(|build| build == windows_build())
}

pub fn set_sieve(good: bool) {
    match good {
        true => write_text(OURS, "Sieve", &windows_build()),
        false => erase(OURS, "Sieve"),
    }
}

pub fn last() -> Option<String> {
    read_text(HKEY_CURRENT_USER, OURS, "Last")
}

pub fn set_last(id: &str) {
    write_text(OURS, "Last", id);
}

// -------------------------------------------------------------------- starting with Windows

pub fn autostart() -> bool {
    let off = read::<64>(HKEY_CURRENT_USER, APPROVED, NAME, RRF_RT_REG_BINARY).is_some_and(|(data, _)| data[0] & 1 != 0);
    read_text(HKEY_CURRENT_USER, RUN, NAME).is_some() && !off
}

pub fn set_autostart(on: bool) {
    match std::env::current_exe() {
        Ok(exe) if on => {
            write_text(RUN, NAME, &format!("\"{}\" --tray", exe.display()));
            erase(APPROVED, NAME);
        }
        _ => erase(RUN, NAME),
    }
}

// -------------------------------------------------------------------- about the system

pub fn light_taskbar() -> bool {
    let key = r"Software\Microsoft\Windows\CurrentVersion\Themes\Personalize";
    read_number(HKEY_CURRENT_USER, key, "SystemUsesLightTheme") == Some(1)
}

pub fn windows_build() -> String {
    read_text(HKEY_LOCAL_MACHINE, r"SOFTWARE\Microsoft\Windows NT\CurrentVersion", "CurrentBuildNumber").unwrap_or_default()
}

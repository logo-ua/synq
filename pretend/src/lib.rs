#![allow(non_snake_case, unused_variables, clippy::all)]
//! The world is described in C:\pretend\world.txt and changed over TCP.
//!
//!     device r 8 {group} {driver} name     r plays, c records; 1 active, 2 disabled, 4 absent, 8 unplugged
//!     node BTHENUM\... {group}             what the Bluetooth bus lists
//!     delay 1200                           how long connecting takes
//!     answer 0                             the headphones do not hear
//!     grab 1                               Windows moves the sound by itself
//!     broken 1                             the sound service has not started

mod ble;
mod radio;
mod sound;

use std::io::{BufRead, BufReader, Write};
use std::sync::{Mutex, MutexGuard, Once};
use std::time::Instant;
use windows::core::{implement, IUnknown, Interface, Result, BOOL, GUID, HRESULT, HSTRING, PCWSTR};
use windows::Win32::Foundation::*;
use windows::Win32::System::Com::{IClassFactory, IClassFactory_Impl};

#[derive(Clone, Debug)]
pub struct End {
    pub id: String,
    pub plays: bool,
    pub state: u32,
    pub group: String,
    pub driver: String,
    pub name: String,
}

pub struct World {
    pub ends: Vec<End>,
    pub nodes: Vec<(String, String)>,
    pub delay: u64,
    pub answer: bool,
    pub grab: bool,
    pub broken: bool,
    pub default: Vec<(i32, String)>,
    pub calls: Vec<String>,
    pub start: Instant,
}

impl World {
    pub fn call(&mut self, what: String) {
        let at = self.start.elapsed().as_millis();
        self.calls.push(format!("{at:>6} {what}"));
    }
}

pub fn guid(text: &str) -> GUID {
    let hex: String = text.chars().filter(char::is_ascii_hexdigit).collect();
    GUID::from_u128(u128::from_str_radix(&hex, 16).unwrap())
}

static WORLD: Mutex<Option<World>> = Mutex::new(None);

pub struct Held(MutexGuard<'static, Option<World>>);
impl std::ops::Deref for Held {
    type Target = World;
    fn deref(&self) -> &World {
        self.0.as_ref().unwrap()
    }
}
impl std::ops::DerefMut for Held {
    fn deref_mut(&mut self) -> &mut World {
        self.0.as_mut().unwrap()
    }
}

pub fn world() -> Held {
    static ONCE: Once = Once::new();
    ONCE.call_once(|| {
        let mut w = World { ends: vec![], nodes: vec![], delay: 1200, answer: true, grab: true, broken: false, default: vec![], calls: vec![], start: Instant::now() };
        for line in std::fs::read_to_string(r"C:\pretend\world.txt").unwrap_or_default().lines() {
            change(&mut w, line);
        }
        *WORLD.lock().unwrap() = Some(w);
        // only the copy that is asked about sound or radio needs to be spoken to
        std::thread::spawn(serve);
    });
    Held(WORLD.lock().unwrap())
}

fn change(w: &mut World, line: &str) -> Option<()> {
    let (word, rest) = line.trim().split_once(' ')?;
    match word {
        "device" => {
            let p: Vec<&str> = rest.splitn(5, ' ').collect();
            let id = format!("{{0.0.{}.00000000}}.{{0000000{}-1111-2222-3333-444444444444}}", if p[0] == "r" { 0 } else { 1 }, w.ends.len() + 1);
            if p[1] == "1" && p[0] == "r" && w.default.is_empty() {
                w.default = vec![(0, id.clone()), (1, id.clone()), (2, id.clone())];
            }
            w.ends.push(End { id, plays: p[0] == "r", state: p[1].parse().ok()?, group: p[2].into(), driver: p[3].into(), name: p[4].into() });
        }
        "node" => {
            let (id, group) = rest.split_once(' ')?;
            w.nodes.push((id.into(), group.into()));
        }
        "delay" => w.delay = rest.parse().ok()?,
        "answer" => w.answer = rest == "1",
        "grab" => w.grab = rest == "1",
        "broken" => w.broken = rest == "1",
        _ => return None,
    }
    Some(())
}

fn serve() {
    let Ok(door) = std::net::TcpListener::bind("127.0.0.1:5610") else { return };
    for guest in door.incoming().flatten() {
        let mut to = guest.try_clone().unwrap();
        for line in BufReader::new(guest).lines().map_while(|l| l.ok()) {
            let answer = obey(&line);
            if write!(to, "{answer}\n.\n").is_err() {
                break;
            }
        }
    }
}

fn obey(line: &str) -> String {
    let (word, rest) = line.split_once(' ').unwrap_or((line, ""));
    match word {
        "calls" => std::mem::take(&mut world().calls).join("\n"),
        "state" => {
            let n: Vec<u32> = rest.split(' ').map(|n| n.parse().unwrap()).collect();
            sound::set_state(n[0] as usize, n[1]);
            "ok".into()
        }
        "default" => format!("{:?}", world().default),
        "ble" => radio::shine(rest),
        "stopradio" => radio::stop(),
        _ => change(&mut world(), line).map_or("?", |()| "ok").into(),
    }
}

// -------------------------------------------------------------------- the ways in

#[implement(IClassFactory)]
struct Factory(GUID);

impl IClassFactory_Impl for Factory_Impl {
    fn CreateInstance(&self, _: windows::core::Ref<IUnknown>, iid: *const GUID, out: *mut *mut core::ffi::c_void) -> Result<()> {
        let object: IUnknown = if self.0 == sound::POLICY { sound::policy() } else { sound::system() };
        unsafe { object.query(iid, out).ok() }
    }
    fn LockServer(&self, _: BOOL) -> Result<()> {
        Ok(())
    }
}

#[no_mangle]
extern "system" fn DllGetClassObject(class: *const GUID, iid: *const GUID, out: *mut *mut core::ffi::c_void) -> HRESULT {
    drop(world());
    let factory: IUnknown = Factory(unsafe { *class }).into();
    unsafe { factory.query(iid, out) }
}

#[no_mangle]
extern "system" fn DllGetActivationFactory(name: *mut core::ffi::c_void, out: *mut *mut core::ffi::c_void) -> HRESULT {
    drop(world());
    let name: &HSTRING = unsafe { core::mem::transmute(&name) };
    if *name != "Windows.Devices.Bluetooth.Advertisement.BluetoothLEAdvertisementWatcher" {
        return CLASS_E_CLASSNOTAVAILABLE;
    }
    unsafe { *out = radio::factory().into_raw() };
    S_OK
}

#[no_mangle]
extern "system" fn DllCanUnloadNow() -> HRESULT {
    S_FALSE
}

// -------------------------------------------------------------------- the same file also plays cfgmgr32.dll

fn nodes() -> Vec<(String, String)> {
    let mut all = Vec::new();
    for line in std::fs::read_to_string(r"C:\pretend\world.txt").unwrap_or_default().lines() {
        if let Some((id, group)) = line.strip_prefix("node ").and_then(|r| r.split_once(' ')) {
            all.push((id.to_owned(), group.to_owned()));
        }
    }
    all
}

fn list() -> Vec<u16> {
    nodes().iter().flat_map(|(id, _)| id.encode_utf16().chain([0]).collect::<Vec<_>>()).chain([0]).collect()
}

#[no_mangle]
extern "system" fn CM_Get_Device_ID_List_SizeW(size: *mut u32, filter: PCWSTR, flags: u32) -> u32 {
    assert_eq!((unsafe { filter.to_string().unwrap() }.as_str(), flags), ("BTHENUM", 1));
    unsafe { *size = list().len() as u32 };
    0
}

#[no_mangle]
extern "system" fn CM_Get_Device_ID_ListW(filter: PCWSTR, buffer: *mut u16, size: u32, flags: u32) -> u32 {
    let list = list();
    if (size as usize) < list.len() {
        return 0x1a;
    }
    unsafe { buffer.copy_from(list.as_ptr(), list.len()) };
    0
}

#[no_mangle]
extern "system" fn CM_Locate_DevNodeW(node: *mut u32, id: PCWSTR, flags: u32) -> u32 {
    let id = unsafe { id.to_string().unwrap() };
    match nodes().iter().position(|(n, _)| *n == id) {
        Some(i) => {
            unsafe { *node = i as u32 + 1 };
            0
        }
        None => 0x0d,
    }
}

#[repr(C)]
struct Key(GUID, u32);

#[no_mangle]
extern "system" fn CM_Get_DevNode_PropertyW(node: u32, key: *const Key, kind: *mut u32, buffer: *mut GUID, size: *mut u32, _: u32) -> u32 {
    let key = unsafe { &*key };
    let nodes = nodes();
    let Some((_, group)) = nodes.get(node as usize - 1) else { return 5 };
    if (key.0, key.1) != (GUID::from_u128(0x8c7ed206_3f8a_4827_b3ab_ae9e1faefc6c), 2) || unsafe { *size } < 16 {
        return 0x25;
    }
    unsafe {
        *kind = 13;
        *size = 16;
        *buffer = guid(group);
    }
    0
}

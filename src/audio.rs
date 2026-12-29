//! The sound side of Windows. Headphones connect the moment somebody asks their
//! driver to: this is what the button "Connect" in the sound settings does.

use crate::brain::Device;
use crate::devices::{self, Endpoint, Models};
use crate::note;
use std::sync::mpsc::{channel, RecvTimeoutError, Sender};
use std::time::Duration;
use windows::core::{implement, interface, IUnknown, IUnknown_Vtbl, Interface, Result, GUID, HRESULT, HSTRING, PCWSTR, PWSTR};
use windows::Win32::Devices::DeviceAndDriverInstallation::*;
use windows::Win32::Devices::FunctionDiscovery::{PKEY_DeviceInterface_FriendlyName, PKEY_Device_ContainerId};
use windows::Win32::Devices::Properties::{DEVPKEY_Device_ContainerId, DEVPROPTYPE};
use windows::Win32::Foundation::{HWND, LPARAM, PROPERTYKEY, WPARAM};
use windows::Win32::Media::Audio::*;
use windows::Win32::Media::KernelStreaming::{IKsControl, KSIDENTIFIER, KSIDENTIFIER_0, KSIDENTIFIER_0_0};
use windows::Win32::System::Com::*;
use windows::Win32::System::Variant::{VT_CLSID, VT_LPWSTR};
use windows::Win32::UI::Shell::PropertiesSystem::IPropertyStore;
use windows::Win32::UI::WindowsAndMessaging::PostMessageW;

/// Bluetooth headphones understand two wishes, both documented by Microsoft.
const BLUETOOTH_AUDIO: GUID = GUID::from_u128(0x7fa06c40_b8f6_4c7e_8556_e8c33a12e54d);
#[derive(Debug, Clone, Copy)]
pub enum Wish {
    Connect = 0,
    Disconnect = 1,
}
const GET: u32 = 1;
const AGAIN: Duration = Duration::from_secs(4);

/// Everything found in one look around.
pub struct Found {
    pub endpoints: Vec<Endpoint>,
    pub devices: Vec<Device>,
}

pub struct Audio(Sender<()>);

impl Audio {
    /// Looks around now and whenever something changes; every result goes to the
    /// window as `message` with a boxed `Found`.
    pub fn watch(window: HWND, message: u32) -> Self {
        let (bell, rings) = channel();
        let to = window.0 as isize;
        let ear = bell.clone();
        std::thread::spawn(move || {
            let _ = unsafe { CoInitializeEx(None, COINIT_MULTITHREADED) };
            let system = match system() {
                Ok(system) => system,
                Err(e) => return note!("audio: not available: {e}"),
            };
            let ear: IMMNotificationClient = Ear(ear).into();
            // whoever cannot hear of changes has to look for them
            let heard = unsafe { system.RegisterEndpointNotificationCallback(&ear) };
            if let Err(e) = &heard {
                note!("audio: changes will go unnoticed: {e}");
            }
            let mut good = heard.is_ok();
            loop {
                match if good { rings.recv().map_err(RecvTimeoutError::from) } else { rings.recv_timeout(AGAIN) } {
                    Ok(()) | Err(RecvTimeoutError::Timeout) => {}
                    Err(RecvTimeoutError::Disconnected) => break,
                }
                // one change of state rings a dozen times
                while rings.try_recv().is_ok() {}
                let list = list(&system);
                // right after sign-in the sound service may still be on its way
                good = heard.is_ok() && list.is_ok();
                let endpoints = list.unwrap_or_else(|e| {
                    note!("audio: no list: {e}");
                    Vec::new()
                });
                let found = Found { devices: devices::gather(&endpoints, &models()), endpoints };
                let found = Box::into_raw(Box::new(found));
                let sent = unsafe { PostMessageW(Some(HWND(to as _)), message, WPARAM(0), LPARAM(found as isize)) };
                if sent.is_err() {
                    drop(unsafe { Box::from_raw(found) });
                }
                std::thread::sleep(Duration::from_millis(40));
            }
        });
        let audio = Self(bell);
        audio.look();
        audio
    }

    pub fn look(&self) {
        let _ = self.0.send(());
    }
}

fn system() -> Result<IMMDeviceEnumerator> {
    unsafe { CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL) }
}

/// Does something slow away from the window.
fn aside(work: impl FnOnce(&IMMDeviceEnumerator) + Send + 'static) {
    std::thread::spawn(move || {
        let _ = unsafe { CoInitializeEx(None, COINIT_MULTITHREADED) };
        match system() {
            Ok(system) => work(&system),
            Err(e) => note!("audio: not available: {e}"),
        }
        unsafe { CoUninitialize() };
    });
}

// -------------------------------------------------------------------- looking around

fn list(system: &IMMDeviceEnumerator) -> Result<Vec<Endpoint>> {
    let mut all = Vec::new();
    unsafe {
        for (flow, plays) in [(eRender, true), (eCapture, false)] {
            let these = system.EnumAudioEndpoints(flow, DEVICE_STATE(DEVICE_STATEMASK_ALL))?;
            for i in 0..these.GetCount()? {
                // one broken device must not hide the others
                if let Ok(e) = these.Item(i).and_then(|device| describe(&device, plays)) {
                    all.push(e);
                }
            }
        }
    }
    Ok(all)
}

unsafe fn describe(device: &IMMDevice, plays: bool) -> Result<Endpoint> {
    unsafe {
        let state = device.GetState()?;
        let store = device.OpenPropertyStore(STGM_READ)?;
        // switched off by hand in the settings: it will not play, but its driver still listens
        let absent = state == DEVICE_STATE_NOTPRESENT || state == DEVICE_STATE_DISABLED;
        let name = name(&store).unwrap_or_default();
        Ok(Endpoint {
            id: take(device.GetId()?),
            group: container(&store).unwrap_or_else(|| devices::plain(&name)),
            name,
            driver: if state == DEVICE_STATE_NOTPRESENT { String::new() } else { driver(device).unwrap_or_default() },
            active: state == DEVICE_STATE_ACTIVE,
            absent,
            plays,
        })
    }
}

/// Text that has to be given back to Windows after reading.
unsafe fn take(text: PWSTR) -> String {
    unsafe {
        let copy = text.to_string().unwrap_or_default();
        CoTaskMemFree(Some(text.0 as _));
        copy
    }
}

unsafe fn name(store: &IPropertyStore) -> Option<String> {
    unsafe {
        let value = store.GetValue(&PKEY_DeviceInterface_FriendlyName).ok()?;
        let value = &value.Anonymous.Anonymous;
        (value.vt == VT_LPWSTR).then(|| value.Anonymous.pwszVal.to_string().ok())?
    }
}

unsafe fn container(store: &IPropertyStore) -> Option<String> {
    unsafe {
        let value = store.GetValue(&PKEY_Device_ContainerId).ok()?;
        let value = &value.Anonymous.Anonymous;
        match value.vt {
            VT_CLSID if !value.Anonymous.puuid.is_null() => Some(format!("{:?}", *value.Anonymous.puuid)),
            VT_LPWSTR => value.Anonymous.pwszVal.to_string().ok().map(|id| id.trim_matches(['{', '}']).to_ascii_uppercase()),
            _ => None,
        }
    }
}

/// Follows the cable from the endpoint to the driver behind it.
unsafe fn driver(device: &IMMDevice) -> Result<String> {
    unsafe {
        let topology: IDeviceTopology = device.Activate(CLSCTX_ALL, None)?;
        let plug = topology.GetConnector(0)?;
        let through_part = || plug.GetConnectedTo()?.cast::<IPart>()?.GetTopologyObject()?.GetDeviceId();
        through_part().or_else(|_| plug.GetDeviceIdConnectedTo()).map(|id| take(id))
    }
}

/// Asks the Bluetooth part of Windows which models are paired. Sound devices do
/// not always tell, and a pair may have been given any name.
fn models() -> Models {
    let mut found = Models::new();
    let ids = unsafe {
        let mut size = 0;
        let bus = windows::core::w!("BTHENUM");
        if CM_Get_Device_ID_List_SizeW(&mut size, bus, CM_GETIDLIST_FILTER_ENUMERATOR) != CR_SUCCESS {
            return found;
        }
        let mut ids = vec![0u16; size as usize];
        if CM_Get_Device_ID_ListW(bus, &mut ids, CM_GETIDLIST_FILTER_ENUMERATOR) != CR_SUCCESS {
            return found;
        }
        ids
    };
    for id in ids.split(|c| *c == 0).filter(|id| !id.is_empty()).map(String::from_utf16_lossy) {
        let Some(model) = devices::model_in(&id) else { continue };
        let (mut node, mut group) = (0, GUID::zeroed());
        let (mut kind, mut size) = (DEVPROPTYPE(0), size_of::<GUID>() as u32);
        let known = unsafe {
            CM_Locate_DevNodeW(&mut node, &HSTRING::from(id), CM_LOCATE_DEVNODE_PHANTOM) == CR_SUCCESS
                && CM_Get_DevNode_PropertyW(node, &DEVPKEY_Device_ContainerId, &mut kind, Some((&raw mut group).cast()), &mut size, 0) == CR_SUCCESS
        };
        if known {
            found.push((format!("{group:?}"), model));
        }
    }
    found
}

/// Rings whenever anything about sound changes. Windows waits for the answer, so
/// nothing else may happen here.
#[implement(IMMNotificationClient)]
struct Ear(Sender<()>);

impl IMMNotificationClient_Impl for Ear_Impl {
    fn OnDeviceStateChanged(&self, _: &PCWSTR, _: DEVICE_STATE) -> Result<()> {
        let _ = self.0.send(());
        Ok(())
    }
    fn OnDeviceAdded(&self, _: &PCWSTR) -> Result<()> {
        let _ = self.0.send(());
        Ok(())
    }
    fn OnDeviceRemoved(&self, _: &PCWSTR) -> Result<()> {
        let _ = self.0.send(());
        Ok(())
    }
    fn OnDefaultDeviceChanged(&self, _: EDataFlow, _: ERole, _: &PCWSTR) -> Result<()> {
        Ok(())
    }
    fn OnPropertyValueChanged(&self, _: &PCWSTR, _: &PROPERTYKEY) -> Result<()> {
        Ok(())
    }
}

// -------------------------------------------------------------------- asking

/// Asks every driver of the pair, music first. The answer comes later as a
/// change of state, if they were there to hear it.
pub fn ask(endpoints: &[Endpoint], group: &str, wish: Wish) {
    let mut drivers: Vec<String> = Vec::new();
    for e in devices::of_group(endpoints, group) {
        if !e.driver.is_empty() && !drivers.contains(&e.driver) {
            drivers.push(e.driver.clone());
        }
    }
    if drivers.is_empty() {
        note!("{wish:?}: no driver to ask");
    }
    aside(move |system| {
        for driver in drivers {
            let kind = if driver.to_ascii_lowercase().contains("bthhfenum") { "calls" } else { "music" };
            match unsafe { ask_driver(system, &driver, wish) } {
                Ok(()) => note!("{wish:?}: {kind} asked"),
                Err(e) => note!("{wish:?}: {kind} refused: {e}"),
            }
        }
    });
}

unsafe fn ask_driver(system: &IMMDeviceEnumerator, driver: &str, wish: Wish) -> Result<()> {
    unsafe {
        let control: IKsControl = system.GetDevice(&HSTRING::from(driver))?.Activate(CLSCTX_ALL, None)?;
        let property = KSIDENTIFIER {
            Anonymous: KSIDENTIFIER_0 { Anonymous: KSIDENTIFIER_0_0 { Set: BLUETOOTH_AUDIO, Id: wish as u32, Flags: GET } },
        };
        let mut returned = 0;
        control.KsProperty(&property, size_of_val(&property) as u32, std::ptr::null_mut(), 0, &mut returned)
    }
}

/// Windows moves the sound to new headphones by itself, unless another choice was
/// made once. Whoever connects them wants to hear them, so check and correct.
pub fn make_default(endpoints: &[Endpoint], group: &str) {
    let mine = devices::of_group(endpoints, group);
    let Some(id) = mine.iter().find(|e| e.plays && e.active).map(|e| e.id.clone()) else { return };
    aside(move |system| {
        for wait in [300, 1_200] {
            std::thread::sleep(Duration::from_millis(wait));
            for role in [eConsole, eMultimedia] {
                let now = unsafe { system.GetDefaultAudioEndpoint(eRender, role).and_then(|d| d.GetId()).map(|id| take(id)) };
                if now.as_ref() != Ok(&id) {
                    note!("default output: {}", unsafe { set_default(&id, role) });
                }
            }
        }
    });
}

unsafe fn set_default(id: &str, role: ERole) -> HRESULT {
    unsafe {
        let policy: Result<IPolicyConfig> = CoCreateInstance(&POLICY, None, CLSCTX_ALL);
        match policy {
            Ok(policy) => policy.SetDefaultEndpoint(PCWSTR(HSTRING::from(id).as_ptr()), role),
            Err(e) => e.code(),
        }
    }
}

/// The interface behind the sound settings. Microsoft does not document it, but
/// it has stayed the same since Windows 7. Only the eleventh method is needed.
const POLICY: GUID = GUID::from_u128(0x870af99c_171d_4f9e_af0d_e63df40c2bc9);

#[allow(non_snake_case)]
mod policy {
    use super::*;

    #[interface("f8679f50-850a-41cf-9c72-430f290290c8")]
    pub unsafe trait IPolicyConfig: IUnknown {
        unsafe fn GetMixFormat(&self) -> HRESULT;
        unsafe fn GetDeviceFormat(&self) -> HRESULT;
        unsafe fn ResetDeviceFormat(&self) -> HRESULT;
        unsafe fn SetDeviceFormat(&self) -> HRESULT;
        unsafe fn GetProcessingPeriod(&self) -> HRESULT;
        unsafe fn SetProcessingPeriod(&self) -> HRESULT;
        unsafe fn GetShareMode(&self) -> HRESULT;
        unsafe fn SetShareMode(&self) -> HRESULT;
        unsafe fn GetPropertyValue(&self) -> HRESULT;
        unsafe fn SetPropertyValue(&self) -> HRESULT;
        pub unsafe fn SetDefaultEndpoint(&self, id: PCWSTR, role: ERole) -> HRESULT;
    }
}
use policy::IPolicyConfig;

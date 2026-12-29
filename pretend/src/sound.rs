use crate::{world, End};
use std::ffi::c_void;
use std::sync::Mutex;
use std::time::Duration;
use windows::core::{implement, interface, IUnknown, IUnknown_Vtbl, Interface, Ref, Result, BOOL, GUID, HRESULT, HSTRING, PCWSTR, PWSTR};
use windows::Win32::Devices::FunctionDiscovery::{PKEY_DeviceInterface_FriendlyName, PKEY_Device_ContainerId};
use windows::Win32::Foundation::*;
use windows::Win32::Media::Audio::*;
use windows::Win32::Media::KernelStreaming::{IKsControl, IKsControl_Impl, KSIDENTIFIER};
use windows::Win32::System::Com::StructuredStorage::{PROPVARIANT, PROPVARIANT_0, PROPVARIANT_0_0, PROPVARIANT_0_0_0};
use windows::Win32::System::Com::{CoTaskMemAlloc, CLSCTX, STGM};
use windows::Win32::System::Variant::{VARENUM, VT_CLSID, VT_LPWSTR};
use windows::Win32::UI::Shell::PropertiesSystem::{IPropertyStore, IPropertyStore_Impl};

pub const POLICY: GUID = GUID::from_u128(0x870af99c_171d_4f9e_af0d_e63df40c2bc9);

struct Ears(Vec<IMMNotificationClient>);
unsafe impl Send for Ears {}
static EARS: Mutex<Ears> = Mutex::new(Ears(Vec::new()));

pub fn system() -> IUnknown {
    System.into()
}
pub fn policy() -> IUnknown {
    let p: IPolicyConfig = Policy.into();
    p.into()
}

fn text(s: &str) -> PWSTR {
    let wide: Vec<u16> = s.encode_utf16().chain([0]).collect();
    unsafe {
        let to = CoTaskMemAlloc(wide.len() * 2) as *mut u16;
        to.copy_from(wide.as_ptr(), wide.len());
        PWSTR(to)
    }
}

/// Changes a state the way Windows does: tells everybody, several times.
pub fn set_state(i: usize, state: u32) {
    let (id, changed) = {
        let mut w = world();
        let changed = std::mem::replace(&mut w.ends[i].state, state) != state;
        let end = w.ends[i].clone();
        if state == 1 && end.plays && w.grab {
            for role in 0..3 {
                w.default.retain(|(r, _)| *r != role);
                w.default.push((role, end.id.clone()));
            }
        }
        if state != 1 {
            if let Some(other) = w.ends.iter().find(|e| e.state == 1 && e.plays).map(|e| e.id.clone()) {
                for d in w.default.iter_mut().filter(|d| d.1 == end.id) {
                    d.1 = other.clone();
                }
            }
        }
        (HSTRING::from(end.id), changed)
    };
    let ears: Vec<_> = EARS.lock().unwrap().0.clone();
    for ear in ears {
        unsafe {
            if changed {
                let _ = ear.OnDeviceStateChanged(&id, DEVICE_STATE(state));
            }
            for _ in 0..4 {
                let _ = ear.OnPropertyValueChanged(&id, PKEY_Device_ContainerId);
            }
            let _ = ear.OnDefaultDeviceChanged(eRender, eConsole, &id);
        }
    }
}

#[implement(IMMDeviceEnumerator)]
struct System;
impl IMMDeviceEnumerator_Impl for System_Impl {
    fn EnumAudioEndpoints(&self, flow: EDataFlow, mask: DEVICE_STATE) -> Result<IMMDeviceCollection> {
        let w = world();
        if w.broken {
            return Err(HRESULT(0x88890010u32 as i32).into());
        }
        let these = w.ends.iter().filter(|e| (flow == eAll || (flow == eRender) == e.plays) && mask.0 & e.state != 0).cloned().collect();
        Ok(Several(these).into())
    }
    fn GetDefaultAudioEndpoint(&self, flow: EDataFlow, role: ERole) -> Result<IMMDevice> {
        let id = world().default.iter().find(|(r, _)| *r == role.0).map(|(_, id)| id.clone());
        match id {
            Some(id) if flow == eRender => self.GetDevice(&PCWSTR(HSTRING::from(id).as_ptr())),
            _ => Err(HRESULT(0x80070490u32 as i32).into()),
        }
    }
    fn GetDevice(&self, id: &PCWSTR) -> Result<IMMDevice> {
        let id = unsafe { id.to_string().unwrap() };
        let w = world();
        if let Some(end) = w.ends.iter().find(|e| e.id == id) {
            return Ok(One(end.clone()).into());
        }
        if w.ends.iter().any(|e| e.driver == id) {
            return Ok(One(End { id, plays: true, state: 1, group: String::new(), driver: String::new(), name: String::new() }).into());
        }
        Err(HRESULT(0x80070490u32 as i32).into())
    }
    fn RegisterEndpointNotificationCallback(&self, client: Ref<IMMNotificationClient>) -> Result<()> {
        EARS.lock().unwrap().0.push(client.ok()?.clone());
        world().call("registered".into());
        Ok(())
    }
    fn UnregisterEndpointNotificationCallback(&self, _: Ref<IMMNotificationClient>) -> Result<()> {
        Ok(())
    }
}

#[implement(IMMDeviceCollection)]
struct Several(Vec<End>);
impl IMMDeviceCollection_Impl for Several_Impl {
    fn GetCount(&self) -> Result<u32> {
        Ok(self.0.len() as u32)
    }
    fn Item(&self, n: u32) -> Result<IMMDevice> {
        Ok(One(self.0[n as usize].clone()).into())
    }
}

#[implement(IMMDevice)]
struct One(End);
impl IMMDevice_Impl for One_Impl {
    fn Activate(&self, iid: *const GUID, _: CLSCTX, _: *const PROPVARIANT, out: *mut *mut c_void) -> Result<()> {
        let iid = unsafe { *iid };
        let object: IUnknown = if iid == IDeviceTopology::IID && self.0.id.starts_with("{0.") {
            // like Windows, which knows nothing of the wiring of what is not there
            if self.0.state == 4 {
                return Err(HRESULT(0x88890004u32 as i32).into());
            }
            Topology(self.0.driver.clone(), false).into()
        } else if iid == IKsControl::IID && self.0.id.starts_with("{2}.") {
            Control(self.0.id.clone()).into()
        } else {
            return Err(E_NOINTERFACE.into());
        };
        unsafe { object.query(&iid, out).ok() }
    }
    fn OpenPropertyStore(&self, _: STGM) -> Result<IPropertyStore> {
        Ok(Store(self.0.clone()).into())
    }
    fn GetId(&self) -> Result<PWSTR> {
        Ok(text(&self.0.id))
    }
    fn GetState(&self) -> Result<DEVICE_STATE> {
        Ok(DEVICE_STATE(self.0.state))
    }
}

fn variant(vt: VARENUM, value: PROPVARIANT_0_0_0) -> PROPVARIANT {
    PROPVARIANT {
        Anonymous: PROPVARIANT_0 {
            Anonymous: std::mem::ManuallyDrop::new(PROPVARIANT_0_0 { vt, wReserved1: 0, wReserved2: 0, wReserved3: 0, Anonymous: value }),
        },
    }
}

#[implement(IPropertyStore)]
struct Store(End);
impl IPropertyStore_Impl for Store_Impl {
    fn GetCount(&self) -> Result<u32> {
        Err(E_NOTIMPL.into())
    }
    fn GetAt(&self, _: u32, _: *mut PROPERTYKEY) -> Result<()> {
        Err(E_NOTIMPL.into())
    }
    fn GetValue(&self, key: *const PROPERTYKEY) -> Result<PROPVARIANT> {
        let key = unsafe { *key };
        Ok(if key == PKEY_DeviceInterface_FriendlyName {
            variant(VT_LPWSTR, PROPVARIANT_0_0_0 { pwszVal: text(&self.0.name) })
        } else if key == PKEY_Device_ContainerId {
            let guid = unsafe { CoTaskMemAlloc(16) } as *mut GUID;
            unsafe { *guid = crate::guid(&self.0.group) };
            variant(VT_CLSID, PROPVARIANT_0_0_0 { puuid: guid })
        } else {
            PROPVARIANT::default()
        })
    }
    fn SetValue(&self, _: *const PROPERTYKEY, _: *const PROPVARIANT) -> Result<()> {
        Err(E_ACCESSDENIED.into())
    }
    fn Commit(&self) -> Result<()> {
        Err(E_ACCESSDENIED.into())
    }
}

/// The wiring of an endpoint, or of the driver on the other end of the cable.
#[implement(IDeviceTopology)]
struct Topology(String, bool);
impl IDeviceTopology_Impl for Topology_Impl {
    fn GetConnectorCount(&self) -> Result<u32> {
        Ok(1)
    }
    fn GetConnector(&self, n: u32) -> Result<IConnector> {
        if n == 0 { Ok(Plug(self.0.clone()).into()) } else { Err(E_INVALIDARG.into()) }
    }
    fn GetSubunitCount(&self) -> Result<u32> {
        Ok(0)
    }
    fn GetSubunit(&self, _: u32) -> Result<ISubunit> {
        Err(E_NOTIMPL.into())
    }
    fn GetPartById(&self, _: u32) -> Result<IPart> {
        Err(E_NOTIMPL.into())
    }
    fn GetDeviceId(&self) -> Result<PWSTR> {
        Ok(text(if self.1 { &self.0 } else { "{0.0.0.0}.endpoint" }))
    }
    fn GetSignalPath(&self, _: Ref<IPart>, _: Ref<IPart>, _: BOOL) -> Result<IPartsList> {
        Err(E_NOTIMPL.into())
    }
}

#[implement(IConnector, IPart)]
struct Plug(String);
impl IConnector_Impl for Plug_Impl {
    fn GetType(&self) -> Result<ConnectorType> {
        Err(E_NOTIMPL.into())
    }
    fn GetDataFlow(&self) -> Result<DataFlow> {
        Err(E_NOTIMPL.into())
    }
    fn ConnectTo(&self, _: Ref<IConnector>) -> Result<()> {
        Err(E_NOTIMPL.into())
    }
    fn Disconnect(&self) -> Result<()> {
        Err(E_NOTIMPL.into())
    }
    fn IsConnected(&self) -> Result<BOOL> {
        Ok(true.into())
    }
    fn GetConnectedTo(&self) -> Result<IConnector> {
        Ok(Plug(self.0.clone()).into())
    }
    fn GetConnectorIdConnectedTo(&self) -> Result<PWSTR> {
        Err(E_NOTIMPL.into())
    }
    fn GetDeviceIdConnectedTo(&self) -> Result<PWSTR> {
        Ok(text(&self.0))
    }
}
impl IPart_Impl for Plug_Impl {
    fn GetName(&self) -> Result<PWSTR> {
        Err(E_NOTIMPL.into())
    }
    fn GetLocalId(&self) -> Result<u32> {
        Err(E_NOTIMPL.into())
    }
    fn GetGlobalId(&self) -> Result<PWSTR> {
        Err(E_NOTIMPL.into())
    }
    fn GetPartType(&self) -> Result<PartType> {
        Err(E_NOTIMPL.into())
    }
    fn GetSubType(&self) -> Result<GUID> {
        Err(E_NOTIMPL.into())
    }
    fn GetControlInterfaceCount(&self) -> Result<u32> {
        Err(E_NOTIMPL.into())
    }
    fn GetControlInterface(&self, _: u32) -> Result<IControlInterface> {
        Err(E_NOTIMPL.into())
    }
    fn EnumPartsIncoming(&self) -> Result<IPartsList> {
        Err(E_NOTIMPL.into())
    }
    fn EnumPartsOutgoing(&self) -> Result<IPartsList> {
        Err(E_NOTIMPL.into())
    }
    fn GetTopologyObject(&self) -> Result<IDeviceTopology> {
        Ok(Topology(self.0.clone(), true).into())
    }
    fn Activate(&self, _: u32, _: *const GUID, _: *mut *mut c_void) -> Result<()> {
        Err(E_NOTIMPL.into())
    }
    fn RegisterControlChangeCallback(&self, _: *const GUID, _: Ref<IControlChangeNotify>) -> Result<()> {
        Err(E_NOTIMPL.into())
    }
    fn UnregisterControlChangeCallback(&self, _: Ref<IControlChangeNotify>) -> Result<()> {
        Err(E_NOTIMPL.into())
    }
}

/// The Bluetooth driver.
#[implement(IKsControl)]
struct Control(String);
impl IKsControl_Impl for Control_Impl {
    fn KsProperty(&self, property: *const KSIDENTIFIER, length: u32, data: *mut c_void, data_length: u32, returned: *mut u32) -> Result<()> {
        let p = unsafe { (*property).Anonymous.Anonymous };
        let mut w = world();
        let which = if self.0.contains("bthhfenum") { "calls" } else { "music" };
        let name = w.ends.iter().find(|e| e.driver == self.0).map(|e| e.name.clone()).unwrap_or_default();
        w.call(format!("KsProperty {which} [{name}] set={:?} id={} flags={} length={length} data={data:?}/{data_length}", p.Set, p.Id, p.Flags));
        if p.Set != GUID::from_u128(0x7fa06c40_b8f6_4c7e_8556_e8c33a12e54d) || p.Flags != 1 || length != 24 || returned.is_null() {
            return Err(E_INVALIDARG.into());
        }
        let mine: Vec<usize> = (0..w.ends.len()).filter(|i| w.ends[*i].driver == self.0).collect();
        let (answer, delay) = (w.answer, w.delay);
        drop(w);
        let (state, delay) = match p.Id {
            0 if answer => (1, delay),
            1 => (8, 150),
            _ => return Ok(()),
        };
        std::thread::spawn(move || {
            std::thread::sleep(Duration::from_millis(delay));
            for i in mine {
                if world().ends[i].state & 9 != 0 {
                    set_state(i, state);
                }
                std::thread::sleep(Duration::from_millis(25));
            }
        });
        Ok(())
    }
    fn KsMethod(&self, _: *const KSIDENTIFIER, _: u32, _: *mut c_void, _: u32, _: *mut u32) -> Result<()> {
        Err(E_NOTIMPL.into())
    }
    fn KsEvent(&self, _: *const KSIDENTIFIER, _: u32, _: *mut c_void, _: u32, _: *mut u32) -> Result<()> {
        Err(E_NOTIMPL.into())
    }
}

#[interface("f8679f50-850a-41cf-9c72-430f290290c8")]
unsafe trait IPolicyConfig: IUnknown {
    unsafe fn a1(&self) -> HRESULT;
    unsafe fn a2(&self) -> HRESULT;
    unsafe fn a3(&self) -> HRESULT;
    unsafe fn a4(&self) -> HRESULT;
    unsafe fn a5(&self) -> HRESULT;
    unsafe fn a6(&self) -> HRESULT;
    unsafe fn a7(&self) -> HRESULT;
    unsafe fn a8(&self) -> HRESULT;
    unsafe fn a9(&self) -> HRESULT;
    unsafe fn a10(&self) -> HRESULT;
    unsafe fn SetDefaultEndpoint(&self, id: PCWSTR, role: ERole) -> HRESULT;
    unsafe fn SetEndpointVisibility(&self, id: PCWSTR, on: i32) -> HRESULT;
}

#[implement(IPolicyConfig)]
struct Policy;
impl IPolicyConfig_Impl for Policy_Impl {
    unsafe fn a1(&self) -> HRESULT {
        E_NOTIMPL
    }
    unsafe fn a2(&self) -> HRESULT {
        E_NOTIMPL
    }
    unsafe fn a3(&self) -> HRESULT {
        E_NOTIMPL
    }
    unsafe fn a4(&self) -> HRESULT {
        E_NOTIMPL
    }
    unsafe fn a5(&self) -> HRESULT {
        E_NOTIMPL
    }
    unsafe fn a6(&self) -> HRESULT {
        E_NOTIMPL
    }
    unsafe fn a7(&self) -> HRESULT {
        E_NOTIMPL
    }
    unsafe fn a8(&self) -> HRESULT {
        E_NOTIMPL
    }
    unsafe fn a9(&self) -> HRESULT {
        E_NOTIMPL
    }
    unsafe fn a10(&self) -> HRESULT {
        E_NOTIMPL
    }
    unsafe fn SetDefaultEndpoint(&self, id: PCWSTR, role: ERole) -> HRESULT {
        let id = unsafe { id.to_string().unwrap() };
        let mut w = world();
        let known = w.ends.iter().find(|e| e.id == id).map(|e| e.name.clone());
        w.call(format!("SetDefaultEndpoint role={} {known:?}", role.0));
        if known.is_none() {
            return E_INVALIDARG;
        }
        w.default.retain(|(r, _)| *r != role.0);
        w.default.push((role.0, id));
        S_OK
    }
    unsafe fn SetEndpointVisibility(&self, _: PCWSTR, _: i32) -> HRESULT {
        world().call("SetEndpointVisibility".into());
        E_NOTIMPL
    }
}

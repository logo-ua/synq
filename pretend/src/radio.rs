use crate::ble::Windows::Devices::Bluetooth::Advertisement::*;
use crate::ble::Windows::Devices::Bluetooth::*;
use crate::world;
use std::sync::Mutex;
use windows::core::{implement, IInspectable, IUnknown, Interface, Ref, Result, GUID, HSTRING};
use windows::Foundation::{DateTime, IReference, TimeSpan, TypedEventHandler};
use windows::Storage::Streams::{IBuffer, IBuffer_Impl};
use windows::Win32::Foundation::*;
use windows::Win32::System::WinRT::{IActivationFactory, IActivationFactory_Impl, IBufferByteAccess, IBufferByteAccess_Impl};
use windows_collections::{IVector, IVectorView};

type OnReceived = TypedEventHandler<BluetoothLEAdvertisementWatcher, BluetoothLEAdvertisementReceivedEventArgs>;
type OnStopped = TypedEventHandler<BluetoothLEAdvertisementWatcher, BluetoothLEAdvertisementWatcherStoppedEventArgs>;

#[derive(Default)]
struct Air {
    on: Option<(IUnknown, OnReceived, OnStopped)>,
}
unsafe impl Send for Air {}
static AIR: Mutex<Air> = Mutex::new(Air { on: None });

pub fn factory() -> IUnknown {
    let f: IActivationFactory = Maker.into();
    f.into()
}

/// "071901... -55": says it the way a radio would, from a thread of its own.
pub fn shine(what: &str) -> String {
    let (hex, strength) = what.split_once(' ').unwrap();
    let data: Vec<u8> = (0..hex.len() / 2).map(|i| u8::from_str_radix(&hex[i * 2..i * 2 + 2], 16).unwrap()).collect();
    let on = AIR.lock().unwrap().on.clone();
    let Some((watcher, received, _)) = on else { return "deaf".into() };
    let args: BluetoothLEAdvertisementReceivedEventArgs = {
        let a: IBluetoothLEAdvertisementReceivedEventArgs = Args(strength.parse().unwrap(), data).into();
        a.cast().unwrap()
    };
    let watcher: BluetoothLEAdvertisementWatcher = watcher.cast().unwrap();
    match received.Invoke(&watcher, &args) {
        Ok(()) => "heard".into(),
        Err(e) => format!("error {e}"),
    }
}

pub fn stop() -> String {
    let Some((watcher, _, stopped)) = AIR.lock().unwrap().on.take() else { return "deaf".into() };
    let args: IBluetoothLEAdvertisementWatcherStoppedEventArgs = Over(BluetoothError::RadioNotAvailable).into();
    let _ = stopped.Invoke(&watcher.cast::<BluetoothLEAdvertisementWatcher>().unwrap(), &args.cast::<BluetoothLEAdvertisementWatcherStoppedEventArgs>().unwrap());
    "ok".into()
}

#[implement(IActivationFactory)]
struct Maker;
impl IActivationFactory_Impl for Maker_Impl {
    fn ActivateInstance(&self) -> Result<IInspectable> {
        let w: IBluetoothLEAdvertisementWatcher = Watcher::default().into();
        w.cast()
    }
}

#[implement(IBluetoothLEAdvertisementWatcher)]
#[derive(Default)]
struct Watcher {
    received: Mutex<Option<OnReceived>>,
    stopped: Mutex<Option<OnStopped>>,
}
impl IBluetoothLEAdvertisementWatcher_Impl for Watcher_Impl {
    fn MinSamplingInterval(&self) -> Result<TimeSpan> {
        Err(E_NOTIMPL.into())
    }
    fn MaxSamplingInterval(&self) -> Result<TimeSpan> {
        Err(E_NOTIMPL.into())
    }
    fn MinOutOfRangeTimeout(&self) -> Result<TimeSpan> {
        Err(E_NOTIMPL.into())
    }
    fn MaxOutOfRangeTimeout(&self) -> Result<TimeSpan> {
        Err(E_NOTIMPL.into())
    }
    fn Status(&self) -> Result<BluetoothLEAdvertisementWatcherStatus> {
        Err(E_NOTIMPL.into())
    }
    fn ScanningMode(&self) -> Result<BluetoothLEScanningMode> {
        Err(E_NOTIMPL.into())
    }
    fn SetScanningMode(&self, mode: BluetoothLEScanningMode) -> Result<()> {
        world().call(format!("scanning mode {}", mode.0));
        Ok(())
    }
    fn SignalStrengthFilter(&self) -> Result<BluetoothSignalStrengthFilter> {
        Err(E_NOTIMPL.into())
    }
    fn SetSignalStrengthFilter(&self, _: Ref<BluetoothSignalStrengthFilter>) -> Result<()> {
        Err(E_NOTIMPL.into())
    }
    fn AdvertisementFilter(&self) -> Result<BluetoothLEAdvertisementFilter> {
        Err(E_NOTIMPL.into())
    }
    fn SetAdvertisementFilter(&self, _: Ref<BluetoothLEAdvertisementFilter>) -> Result<()> {
        Err(E_NOTIMPL.into())
    }
    fn Start(&self) -> Result<()> {
        let (r, s) = (self.received.lock().unwrap().clone(), self.stopped.lock().unwrap().clone());
        world().call(format!("radio start handlers={}{}", r.is_some() as u8, s.is_some() as u8));
        let me: IBluetoothLEAdvertisementWatcher = unsafe { self.cast_object()? };
        AIR.lock().unwrap().on = r.zip(s).map(|(r, s)| (me.cast::<IUnknown>().unwrap(), r, s));
        Ok(())
    }
    fn Stop(&self) -> Result<()> {
        world().call("radio stop".into());
        let was = AIR.lock().unwrap().on.take();
        if let Some((me, _, stopped)) = was {
            struct Later(IUnknown, OnStopped);
            unsafe impl Send for Later {}
            let later = Later(me, stopped);
            std::thread::spawn(move || {
                let later = later;
                let args: IBluetoothLEAdvertisementWatcherStoppedEventArgs = Over(BluetoothError::Success).into();
                let _ = later.1.Invoke(&later.0.cast::<BluetoothLEAdvertisementWatcher>().unwrap(), &args.cast::<BluetoothLEAdvertisementWatcherStoppedEventArgs>().unwrap());
            });
        }
        Ok(())
    }
    fn Received(&self, handler: Ref<OnReceived>) -> Result<i64> {
        *self.received.lock().unwrap() = Some(handler.ok()?.clone());
        Ok(1)
    }
    fn RemoveReceived(&self, _: i64) -> Result<()> {
        Ok(())
    }
    fn Stopped(&self, handler: Ref<OnStopped>) -> Result<i64> {
        *self.stopped.lock().unwrap() = Some(handler.ok()?.clone());
        Ok(2)
    }
    fn RemoveStopped(&self, _: i64) -> Result<()> {
        Ok(())
    }
}

trait CastObject {
    unsafe fn cast_object(&self) -> Result<IBluetoothLEAdvertisementWatcher>;
}
impl CastObject for Watcher_Impl {
    unsafe fn cast_object(&self) -> Result<IBluetoothLEAdvertisementWatcher> {
        use windows::core::IUnknownImpl;
        Ok(self.to_object().to_interface())
    }
}

#[implement(IBluetoothLEAdvertisementWatcherStoppedEventArgs)]
struct Over(BluetoothError);
impl IBluetoothLEAdvertisementWatcherStoppedEventArgs_Impl for Over_Impl {
    fn Error(&self) -> Result<BluetoothError> {
        Ok(self.0)
    }
}

#[implement(IBluetoothLEAdvertisementReceivedEventArgs)]
struct Args(i16, Vec<u8>);
impl IBluetoothLEAdvertisementReceivedEventArgs_Impl for Args_Impl {
    fn RawSignalStrengthInDBm(&self) -> Result<i16> {
        Ok(self.0)
    }
    fn BluetoothAddress(&self) -> Result<u64> {
        Ok(1)
    }
    fn AdvertisementType(&self) -> Result<BluetoothLEAdvertisementType> {
        Err(E_NOTIMPL.into())
    }
    fn Timestamp(&self) -> Result<DateTime> {
        Err(E_NOTIMPL.into())
    }
    fn Advertisement(&self) -> Result<BluetoothLEAdvertisement> {
        let a: IBluetoothLEAdvertisement = Advert(self.1.clone()).into();
        a.cast()
    }
}

#[implement(IBluetoothLEAdvertisement)]
struct Advert(Vec<u8>);
impl IBluetoothLEAdvertisement_Impl for Advert_Impl {
    fn Flags(&self) -> Result<IReference<BluetoothLEAdvertisementFlags>> {
        Err(E_NOTIMPL.into())
    }
    fn SetFlags(&self, _: Ref<IReference<BluetoothLEAdvertisementFlags>>) -> Result<()> {
        Err(E_NOTIMPL.into())
    }
    fn LocalName(&self) -> Result<HSTRING> {
        Err(E_NOTIMPL.into())
    }
    fn SetLocalName(&self, _: &HSTRING) -> Result<()> {
        Err(E_NOTIMPL.into())
    }
    fn ServiceUuids(&self) -> Result<IVector<GUID>> {
        Err(E_NOTIMPL.into())
    }
    fn ManufacturerData(&self) -> Result<IVector<BluetoothLEManufacturerData>> {
        Err(E_NOTIMPL.into())
    }
    fn DataSections(&self) -> Result<IVector<BluetoothLEAdvertisementDataSection>> {
        Err(E_NOTIMPL.into())
    }
    fn GetManufacturerDataByCompanyId(&self, company: u16) -> Result<IVectorView<BluetoothLEManufacturerData>> {
        if company != 0x4c {
            return Ok(Vec::<Option<BluetoothLEManufacturerData>>::new().into());
        }
        let d: IBluetoothLEManufacturerData = Data(self.0.clone()).into();
        Ok(vec![Some(d.cast::<BluetoothLEManufacturerData>()?)].into())
    }
    fn GetSectionsByType(&self, _: u8) -> Result<IVectorView<BluetoothLEAdvertisementDataSection>> {
        Err(E_NOTIMPL.into())
    }
}

#[implement(IBluetoothLEManufacturerData)]
struct Data(Vec<u8>);
impl IBluetoothLEManufacturerData_Impl for Data_Impl {
    fn CompanyId(&self) -> Result<u16> {
        Ok(0x4c)
    }
    fn SetCompanyId(&self, _: u16) -> Result<()> {
        Err(E_NOTIMPL.into())
    }
    fn Data(&self) -> Result<IBuffer> {
        Ok(Bytes(self.0.clone()).into())
    }
    fn SetData(&self, _: Ref<IBuffer>) -> Result<()> {
        Err(E_NOTIMPL.into())
    }
}

#[implement(IBuffer, IBufferByteAccess)]
struct Bytes(Vec<u8>);
impl IBuffer_Impl for Bytes_Impl {
    fn Capacity(&self) -> Result<u32> {
        Ok(self.0.len() as u32)
    }
    fn Length(&self) -> Result<u32> {
        Ok(self.0.len() as u32)
    }
    fn SetLength(&self, _: u32) -> Result<()> {
        Err(E_NOTIMPL.into())
    }
}
impl IBufferByteAccess_Impl for Bytes_Impl {
    fn Buffer(&self) -> Result<*mut u8> {
        Ok(self.0.as_ptr() as *mut u8)
    }
}

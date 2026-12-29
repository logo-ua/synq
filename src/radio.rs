//! Hears a case being opened nearby. Only listens, sends nothing, and is
//! silent whenever there is nothing to wait for.

use crate::note;
use crate::signal;
use windows::core::{Interface, Ref, Result};
use windows::Devices::Bluetooth::Advertisement::*;
use windows::Foundation::TypedEventHandler;
use windows::Storage::Streams::DataWriter;
use windows::Win32::Foundation::{HWND, LPARAM, WPARAM};
use windows::Win32::System::WinRT::IBufferByteAccess;
use windows::Win32::UI::WindowsAndMessaging::PostMessageW;

const APPLE: u16 = 0x004c;
/// How every message of AirPods begins: Apple's number, the kind of message and its
/// length. It is in the part of an announcement that belongs to the maker.
const BEGINNING: [u8; 4] = [0x4c, 0x00, 0x07, 0x19];
const MAKERS: u8 = 0xff;

/// One that listens, and its number.
type Ear = (usize, BluetoothLEAdvertisementWatcher);

pub struct Radio {
    window: HWND,
    /// Sent with a packed signal and its strength.
    heard: u32,
    /// The same, when it has come through the sieve that is on trial.
    sieved: u32,
    /// Sent with the number of the watcher that went silent.
    stopped: u32,
    count: usize,
    ear: Option<Ear>,
    /// Windows can pick out AirPods itself, so that this program is not woken up by
    /// everything that shines in the house. Until that has worked once, one ear
    /// listens without it.
    trial: Option<Ear>,
    trusted: bool,
    /// Something was heard since it began to listen.
    hears: bool,
    wanted: bool,
}

impl Radio {
    pub fn new(window: HWND, heard: u32, sieved: u32, stopped: u32, trusted: bool) -> Self {
        Self { window, heard, sieved, stopped, count: 0, ear: None, trial: None, trusted, hears: false, wanted: false }
    }

    /// Returns false when the radio is not ready yet and it is worth trying later.
    pub fn listen(&mut self, on: bool) -> bool {
        self.wanted = on;
        self.hears = false;
        for (_, watcher) in [self.ear.take(), self.trial.take()].into_iter().flatten() {
            let _ = watcher.Stop();
        }
        if !on {
            return true;
        }
        if self.trusted {
            self.ear = self.start(true).ok();
        }
        if self.ear.is_none() {
            match self.start(false) {
                Ok(ear) => self.ear = Some(ear),
                Err(e) => note!("radio: {e}"),
            }
            if self.ear.is_some() && !self.trusted {
                self.trial = self.start(true).ok();
            }
        }
        self.ear.is_some()
    }

    pub fn heard(&mut self) {
        self.hears = true;
    }

    /// AirPods are here, but the sieve has kept quiet about them: from now on it is on
    /// trial again. True when that is news.
    pub fn doubt(&mut self) -> bool {
        let news = self.wanted && self.trusted && !self.hears;
        if news {
            self.trusted = false;
        }
        news
    }

    /// The sieve has let AirPods through, so from now on it is enough. True when that
    /// is news.
    pub fn trust(&mut self) -> bool {
        let news = !self.trusted;
        self.trusted = true;
        if let Some(trial) = self.trial.take() {
            if let Some((_, watcher)) = self.ear.replace(trial) {
                let _ = watcher.Stop();
            }
        }
        news
    }

    pub fn again(&mut self) -> bool {
        !self.wanted || self.listen(true)
    }

    /// Whether the one that has stopped is still needed.
    pub fn lost(&self, count: usize) -> bool {
        self.wanted && self.ear.as_ref().is_some_and(|(number, _)| *number == count)
    }

    fn start(&mut self, through_sieve: bool) -> Result<Ear> {
        let watcher = BluetoothLEAdvertisementWatcher::new()?;
        if through_sieve {
            let writer = DataWriter::new()?;
            writer.WriteBytes(&BEGINNING)?;
            let sieve = BluetoothLEAdvertisementFilter::new()?;
            sieve.BytePatterns()?.Append(&BluetoothLEAdvertisementBytePattern::Create(MAKERS, 0, &writer.DetachBuffer()?)?)?;
            watcher.SetAdvertisementFilter(&sieve)?;
        }
        self.count += 1;
        let heard = if through_sieve && !self.trusted { self.sieved } else { self.heard };
        let (window, stopped, count) = (self.window.0 as isize, self.stopped, self.count);
        let tell = move |message, w: usize, l: isize| {
            let _ = unsafe { PostMessageW(Some(HWND(window as _)), message, WPARAM(w), LPARAM(l)) };
        };
        watcher.Received(&TypedEventHandler::new(
            move |_, args: Ref<BluetoothLEAdvertisementReceivedEventArgs>| {
                if let Some((signal, strength)) = args.as_ref().and_then(|a| airpods(a).ok().flatten()) {
                    tell(heard, signal.pack(), strength as isize);
                }
                Ok(())
            },
        ))?;
        watcher.Stopped(&TypedEventHandler::new(
            move |_, args: Ref<BluetoothLEAdvertisementWatcherStoppedEventArgs>| {
                note!("radio: stopped, {:?}", args.as_ref().and_then(|a| a.Error().ok()));
                tell(stopped, count, 0);
                Ok(())
            },
        ))?;
        watcher.Start()?;
        Ok((count, watcher))
    }
}

/// Runs for everything that shines nearby, so it gives up as early as it can.
fn airpods(args: &BluetoothLEAdvertisementReceivedEventArgs) -> Result<Option<(signal::Signal, i16)>> {
    let parts = args.Advertisement()?.GetManufacturerDataByCompanyId(APPLE)?;
    for i in 0..parts.Size()? {
        let buffer = parts.GetAt(i)?.Data()?;
        let length = buffer.Length()? as usize;
        let bytes: IBufferByteAccess = buffer.cast()?;
        let data = unsafe { std::slice::from_raw_parts(bytes.Buffer()?, length) };
        let strength = args.RawSignalStrengthInDBm()?;
        if let Some(signal) = signal::read(data, strength) {
            return Ok(Some((signal, strength)));
        }
    }
    Ok(None)
}

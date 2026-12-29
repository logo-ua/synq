//! What AirPods tell everyone nearby, about once a second, while their case is
//! open or they are in use. Nothing here is secret: iPhones read the same thing
//! to show their card.

/// Fainter than this and the case is not next to the computer.
const NEAR: i16 = -70;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Signal {
    /// The number Apple gave to the model, 0x200E for the first AirPods Pro.
    pub model: u16,
    pub place: Place,
    pub near: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Place {
    /// At least one of them is out of the case.
    Out,
    Closed,
    /// Both in the case with the lid open. The number goes up whenever the lid moves.
    Open(u8),
}

/// Reads the part that follows Apple's company number:
/// 07 19 | 01 | model, 2 | status | batteries | case | lid | colour | 1 | encrypted, 16
pub fn read(data: &[u8], rssi: i16) -> Option<Signal> {
    // a zero in the third byte means they are being paired and the rest is laid out differently
    if data.len() != 27 || data[..2] != [0x07, 0x19] || data[2] == 0 {
        return None;
    }
    let (status, lid) = (data[5], data[8]);
    let place = match (status & 0b100 != 0, lid & 0b1000 != 0) {
        (false, _) => Place::Out,
        (true, true) => Place::Closed,
        (true, false) => Place::Open(lid & 0b111),
    };
    Some(Signal { model: u16::from_le_bytes([data[3], data[4]]), place, near: rssi >= NEAR })
}

/// Over-ear models come without a case that could be opened.
pub fn has_case(model: u16) -> bool {
    !matches!(model, 0x200a | 0x201f | 0x202d)
}

/// Some models are known under two numbers.
pub fn same_model(a: u16, b: u16) -> bool {
    let twins = [(0x2030, 0x2036), (0x201f, 0x202d)];
    a == b || twins.contains(&(a.min(b), a.max(b)))
}

/// Packed into one number to travel between threads as a window message.
impl Signal {
    pub fn pack(self) -> usize {
        let place = match self.place {
            Place::Out => 0,
            Place::Closed => 1,
            Place::Open(n) => 8 | n as usize,
        };
        self.model as usize | place << 16 | (self.near as usize) << 20
    }

    pub fn unpack(n: usize) -> Self {
        let place = match n >> 16 & 15 {
            0 => Place::Out,
            1 => Place::Closed,
            open => Place::Open(open as u8 & 7),
        };
        Self { model: n as u16, place, near: n >> 20 & 1 != 0 }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Recorded from real devices, the encrypted end replaced with zeros.
    fn packet(head: [u8; 11]) -> Vec<u8> {
        [&head[..], &[0; 16]].concat()
    }

    #[test]
    fn recorded_signals_are_understood() {
        // AirPods 5 in an open case, as told by the left and by the right one
        for status in [0x35, 0x55] {
            let s = read(&packet([0x07, 0x19, 0x01, 0x30, 0x20, status, 0xaa, 0xba, 0x32, 0x00, 0x05]), -60).unwrap();
            assert_eq!(s, Signal { model: 0x2030, place: Place::Open(2), near: true });
        }
        // AirPods Max on somebody's head
        let s = read(&packet([0x07, 0x19, 0x01, 0x0a, 0x20, 0x22, 0x04, 0x80, 0x01, 0x0f, 0x45]), -80).unwrap();
        assert_eq!(s, Signal { model: 0x200a, place: Place::Out, near: false });
        assert!(!has_case(s.model));
    }

    #[test]
    fn a_closed_lid_is_a_closed_lid() {
        let s = read(&packet([0x07, 0x19, 0x01, 0x0e, 0x20, 0x75, 0xaa, 0xb6, 0x39, 0x00, 0x00]), -40).unwrap();
        assert_eq!((s.model, s.place), (0x200e, Place::Closed));
    }

    #[test]
    fn everything_else_is_ignored() {
        assert_eq!(read(&[0x10, 0x05, 0x2b, 0x18, 0x80, 0x4e, 0xb1], -40), None); // an iPhone nearby
        assert_eq!(read(&[], -40), None);
        assert_eq!(read(&packet([0x07, 0x19, 0x00, 0x0e, 0x20, 0x75, 0, 0, 0, 0, 0]), -40), None); // being paired
        assert_eq!(read(&[0x07; 27], -40), None);
        assert_eq!(read(&[&packet([0x07, 0x19, 0x01, 0x0e, 0x20, 0x75, 0, 0, 0, 0, 0])[..], &[0]].concat(), -40), None);
    }

    #[test]
    fn packing_loses_nothing() {
        for place in [Place::Out, Place::Closed, Place::Open(0), Place::Open(7)] {
            for near in [false, true] {
                let s = Signal { model: 0x2036, place, near };
                assert_eq!(Signal::unpack(s.pack()), s);
            }
        }
    }

    #[test]
    fn twins() {
        assert!(same_model(0x2036, 0x2030) && same_model(0x200e, 0x200e));
        assert!(!same_model(0x2014, 0x2024));
    }
}

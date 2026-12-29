//! Makes headphones out of what Windows lists: every pair shows up as several
//! sound devices, one for music, one or two for calls.

use crate::brain::{Device, State};

/// Music goes through here, in stereo; calls have a device of their own.
const STEREO: &str = "0000110b-0000-1000-8000-00805f9b34fb";
/// Apple's number among the makers of Bluetooth things.
const APPLE: &str = "vid&0001004c_pid&";

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Endpoint {
    pub id: String,
    /// The same for everything that belongs to one physical thing.
    pub group: String,
    /// "AirPods Pro Stereo"
    pub name: String,
    /// The driver behind it: "{2}.\\?\bthenum#{0000110b-…}_vid&0001004c_pid&200e#…"
    pub driver: String,
    pub active: bool,
    /// Windows remembers it, but it is not there at the moment.
    pub absent: bool,
    /// Plays sound, as opposed to a microphone.
    pub plays: bool,
}

/// What the Bluetooth part of Windows knows: which model hides behind a group.
pub type Models = Vec<(String, u16)>;

impl Endpoint {
    pub fn is_stereo(&self) -> bool {
        self.driver.to_ascii_lowercase().contains(STEREO)
    }

    fn is_bluetooth(&self) -> bool {
        // "bthenum" for music, "bthhfenum" for calls
        self.driver.to_ascii_lowercase().contains(r"\\?\bth")
    }


    fn sounds_like_apple(&self) -> bool {
        let name = self.name.to_lowercase();
        ["airpods", "beats"].iter().any(|n| name.contains(n))
    }
}

/// The model out of a name like "BTHENUM\{0000110b-…}_VID&0001004c_PID&200e\7&…".
/// Everything Apple makes for the ears is 0x20..; iPhones and the rest are not wanted.
pub fn model_in(driver: &str) -> Option<u16> {
    let driver = driver.to_ascii_lowercase();
    let at = driver.find(APPLE)? + APPLE.len();
    let model = u16::from_str_radix(driver.get(at..at + 4)?, 16).ok()?;
    (model >> 8 == 0x20).then_some(model)
}

/// "AirPods Pro Stereo", "AirPods Pro - Find My Hands-Free AG Audio" -> "AirPods Pro"
pub fn plain(name: &str) -> String {
    let mut name = name.trim();
    loop {
        let shorter = ["Hands-Free AG Audio", "Hands-Free AG", "Hands-Free", "Avrcp Transport", "Stereo", "- Find My"]
            .iter()
            .find_map(|end| {
                let at = name.len().checked_sub(end.len())?;
                name.get(at..)?.eq_ignore_ascii_case(end).then(|| name[..at].trim_end())
            });
        match shorter {
            Some(rest) => name = rest,
            None => break,
        }
    }
    if name.is_empty() { "AirPods".into() } else { name.into() }
}

/// The endpoints of one pair, the one for music first.
pub fn of_group<'a>(all: &'a [Endpoint], group: &str) -> Vec<&'a Endpoint> {
    let mut mine: Vec<_> = all.iter().filter(|e| e.group == group).collect();
    mine.sort_by_key(|e| (!e.is_stereo(), !e.plays));
    mine
}

pub fn gather(all: &[Endpoint], models: &Models) -> Vec<Device> {
    let model = |e: &Endpoint| {
        model_in(&e.driver).or_else(|| models.iter().find(|(group, _)| *group == e.group).map(|(_, model)| *model))
    };
    let mut groups: Vec<&str> = Vec::new();
    for e in all {
        let apple = model(e).is_some() || (e.sounds_like_apple() && (e.is_bluetooth() || e.absent));
        if apple && !e.group.is_empty() && !groups.contains(&e.group.as_str()) {
            groups.push(&e.group);
        }
    }
    let mut devices: Vec<Device> = groups
        .into_iter()
        .map(|group| {
            let mine = of_group(all, group);
            let present = || mine.iter().filter(|e| !e.absent);
            // connected for calls only does not count while music is still out
            let has_stereo = present().any(|e| e.is_stereo());
            let connected = present().any(|e| e.active && e.plays && (e.is_stereo() || !has_stereo));
            Device {
                id: group.into(),
                name: plain(&mine[0].name),
                model: mine.iter().find_map(|e| model(e)),
                state: match (connected, present().next()) {
                    (true, _) => State::Connected,
                    (_, Some(_)) => State::Ready,
                    _ => State::Absent,
                },
            }
        })
        .collect();
    devices.sort_by(|a, b| a.id.cmp(&b.id)); // the order must not depend on what is connected
    devices
}

#[cfg(test)]
mod tests {
    use super::*;

    fn stereo(group: &str, name: &str, pid: &str, active: bool) -> Endpoint {
        Endpoint {
            id: format!("{{0.0.0.00000000}}.{{{group}-a}}"),
            group: group.into(),
            name: name.into(),
            driver: format!(
                r"{{2}}.\\?\bthenum#{{0000110b-0000-1000-8000-00805f9b34fb}}_vid&0001004c_pid&{pid}#7&2c5f3b0&0&aabbccddeeff_c00000000#{{6994ad04-93ef-11d0-a3cc-00a0c9223196}}\global/00010001"
            ),
            active,
            absent: false,
            plays: true,
        }
    }

    fn calls(group: &str, name: &str, active: bool, plays: bool) -> Endpoint {
        Endpoint {
            id: format!("{group}-{plays}"),
            group: group.into(),
            name: name.into(),
            driver: r"{2}.\\?\bthhfenum#bthhfpaudio#8&1f3b2c5e&0&97#{6994ad04-93ef-11d0-a3cc-00a0c9223196}\global/00010001".into(),
            active,
            absent: false,
            plays,
        }
    }

    #[test]
    fn one_pair_out_of_three_endpoints() {
        let all = [
            calls("g", "AirPods Pro Hands-Free AG Audio", false, false),
            calls("g", "AirPods Pro Hands-Free AG Audio", false, true),
            stereo("g", "AirPods Pro Stereo", "200E", false),
            Endpoint { id: "s".into(), group: "pc".into(), name: "Realtek(R) Audio".into(), driver: r"{2}.\\?\hdaudio#func_01".into(), active: true, plays: true, ..Default::default() },
        ];
        assert_eq!(gather(&all, &vec![]), [Device { id: "g".into(), name: "AirPods Pro".into(), model: Some(0x200e), state: State::Ready }]);
        assert!(of_group(&all, "g")[0].is_stereo());
        assert_eq!(of_group(&all, "g").len(), 3);
    }

    #[test]
    fn connected_means_music_can_play() {
        let state = |music, call| {
            gather(&[calls("g", "x", call, true), stereo("g", "AirPods", "2002", music)], &vec![])[0].state
        };
        assert_eq!(state(false, false), State::Ready);
        assert_eq!(state(false, true), State::Ready);
        assert_eq!(state(true, false), State::Connected);
        // newer versions of Windows show a single device
        let single = Endpoint { active: true, ..calls("g", "AirPods Pro", true, true) };
        assert_eq!(gather(&[single], &vec![])[0].state, State::Connected);
    }

    #[test]
    fn a_name_of_ones_own_and_other_makers() {
        let mut mine = stereo("g", "Олена — навушники Stereo", "2014", false);
        assert_eq!(gather(std::slice::from_ref(&mine), &vec![])[0].name, "Олена — навушники");
        mine.driver = mine.driver.replace("0001004c", "0001009e"); // somebody else's headphones
        assert_eq!(gather(&[mine], &vec![]), []);
        // a cable by Apple is not Bluetooth
        let wired = Endpoint { group: "w".into(), name: "AirPods Max".into(), driver: r"{2}.\\?\usb#vid_05ac&pid_110a".into(), plays: true, active: true, ..Default::default() };
        assert_eq!(gather(&[wired], &vec![]), []);
    }

    #[test]
    fn a_renamed_pair_is_known_by_its_model() {
        let call = calls("g", "Олена", false, true);
        assert_eq!(gather(&[call.clone()], &vec![]), []);
        let found = gather(&[call], &vec![("other".into(), 0x2002), ("g".into(), 0x2014)]);
        assert_eq!((found[0].name.as_str(), found[0].model), ("Олена", Some(0x2014)));
    }

    #[test]
    fn an_iphone_is_not_a_pair_of_headphones() {
        assert_eq!(model_in(r"BTHENUM\{0000110A-0000-1000-8000-00805F9B34FB}_VID&0001004C_PID&7A05\7&2C5F3B0&0&AABBCCDDEEFF_C00000000"), None);
        assert_eq!(model_in(r"BTHENUM\{0000110B-0000-1000-8000-00805F9B34FB}_VID&0001004C_PID&2024\7&2C5F3B0&0&AABBCCDDEEFF_C00000000"), Some(0x2024));
        assert_eq!(model_in("vid&0001004c_pid&20"), None);
        assert_eq!(model_in(""), None);
    }

    #[test]
    fn remembered_but_not_there() {
        let gone = Endpoint { group: "g".into(), name: "AirPods Pro Stereo".into(), absent: true, plays: true, ..Default::default() };
        assert_eq!(gather(&[gone.clone()], &vec![])[0].state, State::Absent);
        assert_eq!(gather(&[gone, stereo("g", "AirPods Pro Stereo", "200e", false)], &vec![])[0].state, State::Ready);
    }

    #[test]
    fn names_lose_their_tails() {
        for (long, short) in [
            ("AirPods Pro Stereo", "AirPods Pro"),
            ("AirPods Pro - Find My", "AirPods Pro"),
            ("AirPods Pro - Find My Hands-Free AG Audio", "AirPods Pro"),
            ("AirPods", "AirPods"),
            ("Stereo", "AirPods"),
            ("Stereo Олени", "Stereo Олени"),
        ] {
            assert_eq!(plain(long), short);
        }
    }
}

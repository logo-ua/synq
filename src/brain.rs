//! Decides what to do. Knows nothing of Windows: it is told what happened and
//! answers with orders, so every situation can be played through in a test.

use crate::signal::{has_case, same_model, Place, Signal};

pub type Id = String;
/// Milliseconds since the computer was started.
pub type Time = u64;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Device {
    pub id: Id,
    pub name: String,
    pub model: Option<u16>,
    pub state: State,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum State {
    Connected,
    /// Paired with this computer and could be connected.
    Ready,
    /// Known, but out of reach of Windows: Bluetooth is off or the pair was removed.
    Absent,
}

#[derive(Debug)]
pub enum Event {
    /// The list of headphones has been read again.
    Devices(Vec<Device>),
    Signal(Signal),
    /// A click or the keyboard shortcut; an id when picked from the menu.
    Toggle(Option<Id>),
    /// The program was started by hand, perhaps for the second time.
    Summon,
    /// The program has just been installed.
    Hello,
    Auto(bool),
    Locked(bool),
    /// The time asked for with `Order::Wake` has come.
    Wake,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Order {
    Connect(Id),
    Disconnect(Id),
    /// Sound should go to them, whatever was used before.
    MakeDefault(Id),
    /// Keep an ear out for a case being opened, or stop.
    Listen(bool),
    Show(Notice),
    Hide,
    Wake(Time),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Notice {
    Connecting(String),
    Connected(String),
    Disconnected(String),
    /// Which ones, to try again at a click.
    Failed(Id),
    /// Nothing was ever paired with this computer.
    Unpaired,
    /// It was, but Windows cannot reach it now, most likely Bluetooth is off.
    Away,
    /// All is ready: the case may be opened, or the icon clicked when there is no case.
    Hello { case: bool },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Mood {
    /// Nothing to connect.
    Empty,
    Idle,
    Connecting,
    Connected,
}

/// When to ask again if they do not answer, counted from the first request.
const RETRIES: [Time; 3] = [3_000, 6_500, 10_500];
const PATIENCE: Time = 15_000;
/// Which of the retries tells that it will take long. An attempt nobody asked for
/// goes on without words from there.
const LONG: usize = 2;
/// Right after the connection ends the case may still be open: that is the end
/// of listening, not the beginning.
const SETTLE: Time = 8_000;
/// Two cases of the same kind, both open, look like one whose lid keeps moving.
const TIRED: Time = 30_000;
/// The second half of a double click.
const DOUBLE: Time = 600;

struct Attempt {
    id: Id,
    since: Time,
    tries: usize,
    /// Nobody asked for it in words, so nobody has to hear that it failed.
    auto: bool,
}

struct Sight {
    at: Time,
    place: Place,
}

#[derive(Default)]
pub struct Brain {
    devices: Vec<Device>,
    auto: bool,
    locked: bool,
    listening: bool,
    started: bool,
    /// Used most recently, so a click means these.
    pub last: Option<Id>,
    attempt: Option<Attempt>,
    /// The end of the connection was asked for here.
    leaving: Option<(Id, Time)>,
    clicked: Option<Time>,
    sight: Option<Sight>,
    settled: Time,
    failed: Option<Time>,
}

impl Brain {
    pub fn new(auto: bool, last: Option<Id>) -> Self {
        Self { auto, last, ..Self::default() }
    }

    pub fn devices(&self) -> &[Device] {
        &self.devices
    }

    pub fn is_auto(&self) -> bool {
        self.auto
    }

    pub fn mood(&self) -> Mood {
        if self.attempt.is_some() {
            Mood::Connecting
        } else if self.connected().is_some() {
            Mood::Connected
        } else if self.devices.iter().any(|d| d.state == State::Ready) {
            Mood::Idle
        } else {
            Mood::Empty
        }
    }

    /// The ones a click is about.
    pub fn target(&self) -> Option<&Device> {
        let ready = || self.devices.iter().filter(|d| d.state == State::Ready);
        let trying = self.attempt.as_ref().and_then(|a| self.find(&a.id));
        trying
            .or_else(|| self.connected())
            .or_else(|| ready().find(|d| Some(&d.id) == self.last.as_ref()))
            .or_else(|| ready().next())
    }

    fn connected(&self) -> Option<&Device> {
        self.devices.iter().find(|d| d.state == State::Connected)
    }

    /// Whether opening a case could mean anything.
    fn waits_for_case(&self) -> bool {
        self.devices.iter().any(|d| d.state == State::Ready && d.model.is_none_or(has_case))
    }

    /// Why there is nothing to connect.
    fn nothing(&self) -> Notice {
        if self.devices.is_empty() { Notice::Unpaired } else { Notice::Away }
    }

    fn find(&self, id: &str) -> Option<&Device> {
        self.devices.iter().find(|d| d.id == id)
    }

    pub fn handle(&mut self, now: Time, event: Event) -> Vec<Order> {
        let mut orders = Vec::new();
        match event {
            Event::Devices(devices) => self.look_over(now, devices, &mut orders),
            Event::Signal(signal) => {
                if let Some(id) = self.hears(now, signal) {
                    self.connect(now, id, true, &mut orders);
                }
            }
            Event::Toggle(id) => {
                if self.clicked.replace(now).is_none_or(|before| now.saturating_sub(before) >= DOUBLE) {
                    self.toggle(now, id, &mut orders);
                }
            }
            Event::Summon => match self.target().map(|d| (d.id.clone(), d.state, d.name.clone())) {
                Some((_, State::Connected, name)) => orders.push(Order::Show(Notice::Connected(name))),
                Some((id, ..)) => self.connect(now, id, false, &mut orders),
                None => orders.push(Order::Show(self.nothing())),
            },
            Event::Hello => orders.push(Order::Show(match self.target() {
                Some(d) if d.state == State::Connected => Notice::Connected(d.name.clone()),
                Some(_) => Notice::Hello { case: self.auto && self.waits_for_case() },
                None => self.nothing(),
            })),
            Event::Auto(on) => self.auto = on,
            Event::Locked(locked) => self.locked = locked,
            Event::Wake => self.keep_trying(now, &mut orders),
        }
        let listen = self.auto && !self.locked && self.mood() == Mood::Idle && self.waits_for_case();
        if listen != self.listening {
            self.listening = listen;
            orders.push(Order::Listen(listen));
        }
        orders
    }

    // ---------------------------------------------------------------- what is there

    fn look_over(&mut self, now: Time, devices: Vec<Device>, orders: &mut Vec<Order>) {
        let was = |id: &str| self.devices.iter().any(|d| d.id == id && d.state == State::Connected);
        let come = devices.iter().find(|d| d.state == State::Connected && !was(&d.id)).cloned();
        let gone = devices.iter().find(|d| d.state != State::Connected && was(&d.id)).cloned();
        let first = !std::mem::replace(&mut self.started, true);
        self.devices = devices;

        if let Some(device) = come {
            let ours = self.attempt.take_if(|a| a.id == device.id).is_some();
            self.last = Some(device.id.clone());
            self.leaving = None;
            self.failed = None;
            if ours {
                orders.push(Order::MakeDefault(device.id));
            }
            // whoever starts the program with AirPods in their ears knows it
            if !first {
                orders.push(Order::Show(Notice::Connected(device.name)));
            }
        } else if let Some(device) = gone {
            self.sight = None;
            self.settled = now + SETTLE;
            if self.leaving.take().is_some_and(|(id, at)| id == device.id && now.saturating_sub(at) < 10_000) {
                orders.push(Order::Show(Notice::Disconnected(device.name)));
            }
        }
        // Bluetooth was switched off in the middle of it
        if self.attempt.as_ref().is_some_and(|a| self.find(&a.id).is_none_or(|d| d.state == State::Absent)) {
            self.attempt = None;
            orders.push(Order::Show(self.nothing()));
        }
    }

    // ---------------------------------------------------------------- the case

    /// Tells a case that has just been opened next to the computer from one that
    /// has been open for a while, and from earbuds on their way back into it.
    fn hears(&mut self, now: Time, signal: Signal) -> Option<Id> {
        if !self.listening {
            return None;
        }
        let ready = || self.devices.iter().filter(|d| d.state == State::Ready);
        let fits = |d: &&Device| match d.model {
            Some(model) => same_model(model, signal.model),
            // the only ones there are
            None => self.devices.len() == 1,
        };
        let device = ready().filter(fits).find(|d| Some(&d.id) == self.last.as_ref()).or_else(|| ready().find(fits))?;

        // an open case far away is not opened until it comes closer
        if !signal.near && matches!(signal.place, Place::Open(_)) {
            return None;
        }
        let before = self.sight.replace(Sight { at: now, place: signal.place });
        let silence = before.as_ref().map_or(Time::MAX, |b| now.saturating_sub(b.at));
        let before = before.map(|b| b.place);
        let failed = |within: Time| self.failed.is_some_and(|at| now.saturating_sub(at) < within);
        let wanted = match (before, signal.place) {
            (None, Place::Open(_)) => now >= self.settled,
            (Some(Place::Closed), Place::Open(_)) => true,
            // the lid has moved although nobody saw it closed
            (Some(Place::Open(a)), Place::Open(b)) => silence > 60_000 || a != b && !failed(TIRED),
            (Some(Place::Out), Place::Open(_)) => silence > 10_000,
            // they did not answer from the case, perhaps they will now
            (Some(Place::Open(_)), Place::Out) => failed(60_000),
            _ => false,
        };
        (wanted && signal.near && has_case(signal.model)).then(|| device.id.clone())
    }

    // ---------------------------------------------------------------- connecting

    fn toggle(&mut self, now: Time, id: Option<Id>, orders: &mut Vec<Order>) {
        let device = match &id {
            Some(id) => self.find(id),
            None => self.target(),
        };
        match device.filter(|d| d.state != State::Absent).map(|d| (d.id.clone(), d.state)) {
            Some((id, State::Connected)) => {
                self.leaving = Some((id.clone(), now));
                orders.push(Order::Disconnect(id));
            }
            Some((id, _)) => self.connect(now, id, false, orders),
            None => orders.push(Order::Show(self.nothing())),
        }
    }

    fn connect(&mut self, now: Time, id: Id, auto: bool, orders: &mut Vec<Order>) {
        let name = self.find(&id).map(|d| d.name.clone()).unwrap_or_default();
        orders.extend([Order::Connect(id.clone()), Order::Show(Notice::Connecting(name)), Order::Wake(RETRIES[0])]);
        self.failed = None;
        self.attempt = Some(Attempt { id, since: now, tries: 0, auto });
    }

    fn keep_trying(&mut self, now: Time, orders: &mut Vec<Order>) {
        let Some(attempt) = &mut self.attempt else { return };
        let spent = now.saturating_sub(attempt.since);
        if spent >= PATIENCE {
            let Some(attempt) = self.attempt.take() else { return };
            self.failed = Some(now);
            // the case may have been opened for a look at the battery and closed again
            orders.push(match self.find(&attempt.id) {
                Some(device) if !attempt.auto => Order::Show(Notice::Failed(device.id.clone())),
                _ => Order::Hide,
            });
            return;
        }
        if RETRIES.get(attempt.tries).is_some_and(|due| spent >= *due) {
            attempt.tries += 1;
            orders.push(Order::Connect(attempt.id.clone()));
            if attempt.auto && attempt.tries == LONG {
                orders.push(Order::Hide);
            }
        }
        let next = RETRIES.get(attempt.tries).copied().unwrap_or(PATIENCE);
        orders.push(Order::Wake(next.saturating_sub(spent).max(50)));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const PRO: u16 = 0x2014;

    fn device(id: &str, model: u16, state: State) -> Device {
        Device { id: id.into(), name: format!("AirPods {id}"), model: Some(model), state }
    }

    /// Plays a story: remembers the clock and what Windows would report.
    struct Story {
        brain: Brain,
        now: Time,
    }

    impl Story {
        /// The program has been running for a while, AirPods are paired and asleep.
        fn new() -> Self {
            let mut s = Self { brain: Brain::new(true, None), now: 100_000 };
            assert_eq!(s.windows_says(State::Ready), [Order::Listen(true)]);
            s
        }
        fn does(&mut self, event: Event) -> Vec<Order> {
            self.brain.handle(self.now, event)
        }
        fn windows_says(&mut self, state: State) -> Vec<Order> {
            self.does(Event::Devices(vec![device("a", PRO, state)]))
        }
        fn hears(&mut self, place: Place) -> Vec<Order> {
            self.does(Event::Signal(Signal { model: PRO, place, near: true }))
        }
        fn after(&mut self, ms: Time) -> &mut Self {
            self.now += ms;
            self
        }
        /// Opens the case and gets connected.
        fn connects(&mut self, count: u8) {
            assert!(self.hears(Place::Open(count)).contains(&Order::Connect("a".into())));
            self.after(1_200).windows_says(State::Connected);
            assert_eq!(self.brain.mood(), Mood::Connected);
        }
    }

    fn connecting() -> Vec<Order> {
        vec![
            Order::Connect("a".into()),
            Order::Show(Notice::Connecting("AirPods a".into())),
            Order::Wake(3_000),
            Order::Listen(false),
        ]
    }

    #[test]
    fn opening_the_case_connects() {
        let mut s = Story::new();
        assert_eq!(s.hears(Place::Open(1)), connecting());
        assert_eq!(s.brain.mood(), Mood::Connecting);
        assert_eq!(
            s.after(1_200).windows_says(State::Connected),
            [Order::MakeDefault("a".into()), Order::Show(Notice::Connected("AirPods a".into()))]
        );
        assert_eq!(s.after(1_800).does(Event::Wake), []); // the timer that is no longer needed
        assert_eq!(s.brain.last.as_deref(), Some("a"));
    }

    #[test]
    fn a_case_left_open_connects_only_once() {
        let mut s = Story::new();
        s.connects(1);
        // the iPhone takes them over while the lid stays open
        assert_eq!(s.after(60_000).windows_says(State::Ready), [Order::Listen(true)]);
        for _ in 0..30 {
            assert_eq!(s.after(900).hears(Place::Open(1)), []);
        }
    }

    #[test]
    fn closing_and_opening_again_connects_again() {
        let mut s = Story::new();
        s.connects(1);
        s.after(5_000).windows_says(State::Ready);
        assert_eq!(s.after(600).hears(Place::Closed), []);
        assert_eq!(s.after(1_500).hears(Place::Open(3)), connecting());
    }

    #[test]
    fn opening_again_later_connects_even_if_the_closing_went_unheard() {
        let mut s = Story::new();
        s.connects(1);
        s.after(5_000).windows_says(State::Ready);
        assert_eq!(s.after(SETTLE + 1).hears(Place::Open(1)), connecting());
    }

    #[test]
    fn putting_them_back_does_not_connect() {
        let mut s = Story::new();
        // worn with the iPhone next to the computer all along
        for _ in 0..5 {
            assert_eq!(s.after(1_000).hears(Place::Out), []);
        }
        assert_eq!(s.after(1_000).hears(Place::Open(4)), []);
        assert_eq!(s.after(1_000).hears(Place::Closed), []);
        // and the next time they are taken out it does
        assert_eq!(s.after(3_600_000).hears(Place::Open(5)), connecting());
    }

    #[test]
    fn putting_them_back_after_the_computer_does_not_connect_either() {
        let mut s = Story::new();
        s.connects(1);
        s.after(600_000).windows_says(State::Ready);
        assert_eq!(s.after(700).hears(Place::Open(3)), []);
        assert_eq!(s.after(700).hears(Place::Open(3)), []);
    }

    #[test]
    fn strangers_and_distant_ones_are_left_alone() {
        let mut s = Story::new();
        let place = Place::Open(1);
        assert_eq!(s.does(Event::Signal(Signal { model: 0x200f, place, near: true })), []);
        assert_eq!(s.does(Event::Signal(Signal { model: PRO, place, near: false })), []);
        // brought closer with the lid still open
        assert_eq!(s.hears(place), connecting());
    }

    #[test]
    fn earbuds_muffled_by_the_head_are_still_seen() {
        let mut s = Story::new();
        let muffled = Signal { model: PRO, place: Place::Out, near: false };
        assert_eq!(s.does(Event::Signal(muffled)), []);
        assert_eq!(s.after(2_000).hears(Place::Open(1)), []); // put back, not taken out
    }

    #[test]
    fn it_asks_again_and_then_gives_up() {
        let mut s = Story::new();
        s.hears(Place::Open(1));
        let (mut asked, mut clock, mut silent) = (vec![0], 0, None);
        let mut orders = connecting();
        loop {
            let Some(wait) = orders.iter().find_map(|o| if let Order::Wake(ms) = o { Some(*ms) } else { None }) else { break };
            clock += wait;
            orders = s.after(wait).does(Event::Wake);
            if orders.contains(&Order::Connect("a".into())) {
                asked.push(clock);
            }
            if orders.contains(&Order::Hide) {
                silent.get_or_insert(clock);
            }
        }
        assert_eq!((asked, clock, silent), (vec![0, 3_000, 6_500, 10_500], PATIENCE, Some(6_500)));
        assert_eq!(orders, [Order::Hide, Order::Listen(true)]);
        // the same open case is not tried for ever…
        assert_eq!(s.after(1_000).hears(Place::Open(1)), []);
        // …but taking one out is worth another try
        assert_eq!(s.after(1_000).hears(Place::Out), connecting());
    }

    #[test]
    fn two_open_cases_do_not_drive_it_mad() {
        let mut s = Story::new();
        let mut tries = 0;
        // a neighbour with the same model sits nearby, and neither pair answers
        for i in 0..600 {
            let mut orders = s.after(200).hears(Place::Open(if i % 2 == 0 { 1 } else { 5 }));
            orders.extend(s.does(Event::Wake));
            tries += orders.contains(&Order::Show(Notice::Connecting("AirPods a".into()))) as u32;
        }
        assert!(tries <= 3, "{tries} attempts in two minutes");
    }

    #[test]
    fn a_click_that_led_nowhere_is_answered() {
        let mut s = Story::new();
        s.does(Event::Toggle(None));
        assert_eq!(
            s.after(PATIENCE).does(Event::Wake),
            [Order::Show(Notice::Failed("a".into())), Order::Listen(true)]
        );
    }

    #[test]
    fn a_double_click_is_one_click() {
        let mut s = Story::new();
        s.windows_says(State::Connected);
        assert_eq!(s.does(Event::Toggle(None)), [Order::Disconnect("a".into())]);
        s.after(150).windows_says(State::Ready);
        assert_eq!(s.after(150).does(Event::Toggle(None)), []);
        assert_eq!(s.after(5_000).does(Event::Toggle(None)), connecting());
    }

    #[test]
    fn starting_it_again_connects_but_never_disconnects() {
        let mut s = Story::new();
        assert_eq!(s.does(Event::Summon), connecting());
        s.after(1_000).windows_says(State::Connected);
        assert_eq!(s.after(1_000).does(Event::Summon), [Order::Show(Notice::Connected("AirPods a".into()))]);
    }

    #[test]
    fn the_greeting_says_what_to_do_next() {
        let mut s = Story::new();
        assert_eq!(s.does(Event::Hello), [Order::Show(Notice::Hello { case: true })]);
        assert_eq!(s.does(Event::Auto(false)), [Order::Listen(false)]);
        assert_eq!(s.does(Event::Hello), [Order::Show(Notice::Hello { case: false })]);
        s.windows_says(State::Connected);
        assert_eq!(s.does(Event::Hello), [Order::Show(Notice::Connected("AirPods a".into()))]);
        s.windows_says(State::Absent);
        assert_eq!(s.does(Event::Hello), [Order::Show(Notice::Away)]);
        s.does(Event::Devices(vec![]));
        assert_eq!(s.does(Event::Hello), [Order::Show(Notice::Unpaired)]);
    }

    #[test]
    fn a_click_connects_and_disconnects() {
        let mut s = Story::new();
        assert_eq!(s.does(Event::Toggle(None)), connecting());
        s.after(1_000).windows_says(State::Connected);
        assert_eq!(s.after(5_000).does(Event::Toggle(None)), [Order::Disconnect("a".into())]);
        assert_eq!(
            s.after(300).windows_says(State::Ready),
            [Order::Show(Notice::Disconnected("AirPods a".into())), Order::Listen(true)]
        );
        // still in the ears: they must not be snatched back
        assert_eq!(s.after(500).hears(Place::Out), []);
    }

    #[test]
    fn an_impatient_click_asks_at_once() {
        let mut s = Story::new();
        s.does(Event::Toggle(None));
        assert!(s.after(1_000).does(Event::Toggle(None)).contains(&Order::Connect("a".into())));
        assert_eq!(s.brain.mood(), Mood::Connecting);
    }

    #[test]
    fn a_later_loss_is_not_our_doing() {
        let mut s = Story::new();
        s.windows_says(State::Connected);
        s.does(Event::Toggle(None)); // Windows did not obey
        assert_eq!(s.after(60_000).windows_says(State::Ready), [Order::Listen(true)]);
    }

    #[test]
    fn without_a_pair_a_click_explains() {
        let mut brain = Brain::new(true, None);
        assert_eq!(brain.handle(0, Event::Devices(vec![])), []);
        assert_eq!(brain.mood(), Mood::Empty);
        assert_eq!(brain.handle(0, Event::Toggle(None)), [Order::Show(Notice::Unpaired)]);
        brain.handle(0, Event::Devices(vec![device("a", PRO, State::Absent)]));
        assert_eq!(brain.handle(5_000, Event::Toggle(None)), [Order::Show(Notice::Away)]);
    }

    #[test]
    fn silence_when_switched_off_or_locked() {
        for event in [Event::Auto(false), Event::Locked(true)] {
            let mut s = Story::new();
            assert_eq!(s.does(event), [Order::Listen(false)]);
            assert_eq!(s.hears(Place::Open(1)), []);
            assert!(s.does(Event::Toggle(None)).contains(&Order::Connect("a".into())), "a click still works");
        }
    }

    #[test]
    fn a_connection_made_by_windows_is_noticed() {
        let mut s = Story::new();
        assert_eq!(
            s.windows_says(State::Connected),
            [Order::Show(Notice::Connected("AirPods a".into())), Order::Listen(false)]
        );
        // but not announced when the program starts in the middle of it
        let mut brain = Brain::new(true, None);
        assert_eq!(brain.handle(0, Event::Devices(vec![device("a", PRO, State::Connected)])), []);
    }

    #[test]
    fn bluetooth_going_off_ends_the_attempt() {
        let mut s = Story::new();
        s.does(Event::Toggle(None));
        assert_eq!(s.after(500).windows_says(State::Absent), [Order::Show(Notice::Away)]);
        assert_eq!((s.brain.mood(), s.after(3_000).does(Event::Wake)), (Mood::Empty, vec![]));
    }

    #[test]
    fn the_right_pair_of_two_is_chosen() {
        let mut brain = Brain::new(true, Some("max".into()));
        let two = || vec![device("pro", PRO, State::Ready), device("max", 0x201f, State::Ready)];
        brain.handle(0, Event::Devices(two()));
        assert_eq!(brain.target().unwrap().id, "max"); // the ones used last
        let orders = brain.handle(50_000, Event::Signal(Signal { model: PRO, place: Place::Open(1), near: true }));
        assert_eq!(orders[0], Order::Connect("pro".into()));
    }

    /// Whatever happens in whatever order, the promises are kept.
    #[test]
    fn chaos() {
        let mut seed = 42u64;
        let mut dice = move |n: u64| {
            seed ^= seed << 13;
            seed ^= seed >> 7;
            seed ^= seed << 17;
            seed % n
        };
        let mut brain = Brain::new(true, None);
        let (mut now, mut listening, mut wake, mut auto, mut locked) = (0, false, None, true, false);
        for _ in 0..300_000 {
            now += [0, 1, 40, 700, 5_000, 90_000][dice(6) as usize];
            let state = [State::Connected, State::Ready, State::Ready, State::Absent][dice(4) as usize];
            let id = ["a", "b"][dice(2) as usize].to_string();
            let event = match dice(12) {
                0 => Event::Devices((0..dice(3)).map(|i| device(["a", "b"][i as usize], [PRO, 0x201f][i as usize], state)).collect()),
                1 => Event::Toggle(None),
                2 => Event::Toggle(Some(id)),
                3 if dice(2) == 0 => Event::Summon,
                3 => Event::Hello,
                4 => {
                    auto = dice(4) > 0;
                    Event::Auto(auto)
                }
                5 => {
                    locked = dice(4) == 0;
                    Event::Locked(locked)
                }
                6 | 7 if wake.is_some_and(|at| now >= at) => {
                    wake = None;
                    Event::Wake
                }
                _ => Event::Signal(Signal {
                    model: [PRO, 0x201f, 0x2002][dice(3) as usize],
                    place: [Place::Out, Place::Closed, Place::Open(dice(8) as u8)][dice(3) as usize],
                    near: dice(4) > 0,
                }),
            };
            for order in brain.handle(now, event) {
                match order {
                    Order::Connect(id) | Order::Disconnect(id) | Order::MakeDefault(id) => {
                        assert_ne!(brain.find(&id).unwrap().state, State::Absent)
                    }
                    Order::Listen(on) => {
                        assert_ne!(on, listening);
                        listening = on;
                    }
                    Order::Wake(ms) => {
                        assert!((50..=PATIENCE).contains(&ms));
                        wake = Some(now + ms);
                    }
                    Order::Show(_) | Order::Hide => {}
                }
            }
            // an attempt always has an end in sight, and the radio works only when it can help
            assert!(brain.mood() != Mood::Connecting || wake.is_some());
            assert!(!listening || auto && !locked && brain.mood() == Mood::Idle);
        }
    }

    #[test]
    fn over_ear_ones_wait_for_a_click() {
        let mut brain = Brain::new(true, None);
        // there is no case to open, so the radio may rest
        assert_eq!(brain.handle(0, Event::Devices(vec![device("max", 0x201f, State::Ready)])), []);
        assert_eq!(brain.handle(0, Event::Hello), [Order::Show(Notice::Hello { case: false })]);
        assert_eq!(brain.handle(9_000, Event::Toggle(None))[0], Order::Connect("max".into()));
    }
}

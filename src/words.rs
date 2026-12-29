// Written by dash/words.py from dash/words.
//! What the program says, in every language it knows.
#![allow(dead_code)]

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Language {
    En,
    Uk,
    Ru,
    Ro,
    He,
}

/// Their codes and what they call themselves.
pub const LANGUAGES: [(Language, &str, &str); 5] = [
    (Language::En, "en", "English"),
    (Language::Uk, "uk", "Українська"),
    (Language::Ru, "ru", "Русский"),
    (Language::Ro, "ro", "Română"),
    (Language::He, "he", "עברית"),
];

impl Language {
    pub fn known(code: &str) -> Option<Self> {
        LANGUAGES.iter().find(|l| l.1 == code).map(|l| l.0)
    }

    /// English when the code says nothing.
    pub fn of(code: &str) -> Self {
        Self::known(code).unwrap_or(Self::En)
    }

    pub fn code(self) -> &'static str {
        LANGUAGES[self as usize].1
    }

    pub fn is_rtl(self) -> bool {
        self == Self::He
    }

    /// Which of the forms goes with a number.
    fn form(self, n: u64) -> usize {
        let (one, hundred) = (n % 10, n % 100);
        match self {
            Self::En => (n != 1) as usize,
            Self::Uk | Self::Ru => match (one, hundred) {
                (1, h) if h != 11 => 0,
                (2..=4, h) if !(12..=14).contains(&h) => 1,
                _ => 2,
            },
            Self::Ro => match n {
                1 => 0,
                0 => 1,
                _ if (1..=19).contains(&hundred) => 1,
                _ => 2,
            },
            Self::He => (n.max(1) as usize - 1).min(2),
        }
    }
}

#[derive(Debug, Clone, Copy)]
pub struct Words(pub [&'static str; 5]);

impl Words {
    pub fn text(&self, language: Language) -> &'static str {
        self.0[language as usize]
    }

    /// Fills the holes: `[("name", "море.jpg")]`.
    pub fn with(&self, language: Language, holes: &[(&str, &str)]) -> String {
        holes.iter().fold(self.text(language).to_owned(), |s, (hole, value)| s.replace(&format!("{{{hole}}}"), value))
    }

    /// The form that goes with a number, with the number in it.
    pub fn many(&self, language: Language, n: u64) -> String {
        let forms: Vec<&str> = self.text(language).split('~').collect();
        forms[language.form(n).min(forms.len() - 1)].replace("{n}", &n.to_string())
    }
}

pub const LANGUAGE: Words = Words(["Language", "Мова", "Язык", "Limbă", "שפה"]);
pub const ABOUT: Words = Words(["About SYNQ", "Про програму", "О программе", "Despre SYNQ", "אודות SYNQ"]);
pub const VERSION: Words = Words(["Version {v}", "Версія {v}", "Версия {v}", "Versiunea {v}", "גרסה {v}"]);
pub const SITE: Words = Words(["Website", "Сайт", "Сайт", "Site web", "אתר"]);
pub const LICENSES: Words = Words(["Licenses", "Ліцензії", "Лицензии", "Licențe", "רישיונות"]);
pub const QUIT: Words = Words(["Quit", "Вийти", "Выйти", "Ieșire", "יציאה"]);
pub const AUTOSTART: Words = Words(["Start with Windows", "Запускати разом із Windows", "Запускать вместе с Windows", "Pornește odată cu Windows", "הפעלה יחד עם Windows"]);
pub const CLOSE: Words = Words(["Close", "Закрити", "Закрыть", "Închide", "סגירה"]);
pub const TAGLINE: Words = Words(["AirPods connect when you open the case", "AirPods на зв’язку, щойно відкрито кейс", "AirPods на связи, как только открыт кейс", "AirPods conectate imediat ce deschizi carcasa", "חיבור AirPods ברגע פתיחת המארז"]);
pub const CONNECTING: Words = Words(["Connecting…", "Підключаю…", "Подключаю…", "Se conectează…", "מתחבר…"]);
pub const CONNECTED: Words = Words(["Connected", "Підключено", "Подключено", "Conectat", "מחובר"]);
pub const DISCONNECTED: Words = Words(["Disconnected", "Відключено", "Отключено", "Deconectat", "מנותק"]);
pub const FAILED: Words = Words(["Could not connect", "Не вдалося підключити", "Не удалось подключить", "Conectarea nu a reușit", "החיבור נכשל"]);
pub const FAILED_DO: Words = Words(["Open the case and click here", "Відкрийте кейс і натисніть сюди", "Откройте кейс и нажмите сюда", "Deschide carcasa și apasă aici", "פתחו את המארז ולחצו כאן"]);
pub const UNPAIRED: Words = Words(["Add your AirPods first", "Спершу додайте AirPods", "Сначала добавьте AirPods", "Mai întâi adaugă AirPods", "הוסיפו קודם את ה-AirPods"]);
pub const UNPAIRED_DO: Words = Words(["Click to open Bluetooth", "Натисніть, щоб відкрити Bluetooth", "Нажмите, чтобы открыть Bluetooth", "Apasă ca să deschizi Bluetooth", "לחצו כדי לפתוח את Bluetooth"]);
pub const AWAY: Words = Words(["No AirPods found", "AirPods не знайдено", "AirPods не найдены", "Nu s-au găsit AirPods", "לא נמצאו AirPods"]);
pub const AWAY_DO: Words = Words(["Click to check Bluetooth", "Натисніть, щоб перевірити Bluetooth", "Нажмите, чтобы проверить Bluetooth", "Apasă ca să verifici Bluetooth", "לחצו כדי לבדוק את Bluetooth"]);
pub const HELLO: Words = Words(["SYNQ is waiting for AirPods", "SYNQ чекає на AirPods", "SYNQ ждёт AirPods", "SYNQ așteaptă AirPods", "SYNQ ממתין ל-AirPods"]);
pub const HELLO_CASE: Words = Words(["Open the case near the computer", "Відкрийте кейс поруч із комп’ютером", "Откройте кейс рядом с компьютером", "Deschide carcasa lângă computer", "פתחו את המארז ליד המחשב"]);
pub const HELLO_ICON: Words = Words(["Click its icon next to the clock", "Натисніть його значок біля годинника", "Нажмите его значок возле часов", "Apasă pictograma de lângă ceas", "לחצו על הסמל שלו ליד השעון"]);
pub const TIP_CONNECTED: Words = Words(["{name} is connected", "{name} підключено", "{name}: подключено", "{name}: conectat", "{name}: מחובר"]);
pub const TIP_CONNECTING: Words = Words(["Connecting {name}…", "Підключаю {name}…", "Подключаю {name}…", "Se conectează {name}…", "מתחבר אל {name}…"]);
pub const CONNECT: Words = Words(["Connect {name}", "Підключити {name}", "Подключить {name}", "Conectează {name}", "חיבור {name}"]);
pub const DISCONNECT: Words = Words(["Disconnect {name}", "Відключити {name}", "Отключить {name}", "Deconectează {name}", "ניתוק {name}"]);
pub const ADD: Words = Words(["Add AirPods…", "Додати AirPods…", "Добавить AirPods…", "Adaugă AirPods…", "הוספת AirPods…"]);
pub const AUTO: Words = Words(["Connect as soon as I open the case", "Підключати, щойно відкрию кейс", "Подключать, как только открою кейс", "Conectează imediat ce deschid carcasa", "להתחבר ברגע שהמארז נפתח"]);

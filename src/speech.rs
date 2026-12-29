//! In which language the program speaks.

use crate::words::{Language, Words, LANGUAGES};
use std::sync::atomic::{AtomicU8, Ordering::Relaxed};

static NOW: AtomicU8 = AtomicU8::new(0);

pub fn language() -> Language {
    LANGUAGES[NOW.load(Relaxed) as usize].0
}

pub fn speak(language: Language) {
    NOW.store(language as u8, Relaxed);
}

/// The words in this language.
pub fn say(words: Words) -> &'static str {
    words.text(language())
}

/// The same about somebody or something with a name.
pub fn about(words: Words, name: &str) -> String {
    words.with(language(), &[("name", name)])
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::words;

    #[test]
    fn it_speaks_as_it_was_told() {
        assert_eq!(language(), Language::En); // until something else is chosen
        for (language, code, own) in LANGUAGES {
            speak(language);
            assert_eq!((language.code(), Language::known(code)), (code, Some(language)));
            assert!(!own.is_empty() && !say(words::QUIT).is_empty());
            assert!(about(words::CONNECT, "AirPods Pro").contains("AirPods Pro"));
        }
        speak(Language::Uk);
        assert_eq!(about(words::TIP_CONNECTED, "AirPods"), "AirPods підключено");
        speak(Language::En);
        assert_eq!(Language::of("xx"), Language::En);
        assert!(Language::He.is_rtl() && !Language::Ro.is_rtl());
    }
}

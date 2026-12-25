use gpui_kit::SharedString;

pub use crate::locales::tr;

/// GUI dili: Türkçe (`Tr`) veya İngilizce (`En`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum Lang {
    #[default]
    Tr,
    En,
}

impl Lang {
    pub fn from_code(code: &str) -> Self {
        if code.trim().eq_ignore_ascii_case("en") {
            Lang::En
        } else {
            Lang::Tr
        }
    }

    pub fn code(self) -> &'static str {
        match self {
            Lang::Tr => "tr",
            Lang::En => "en",
        }
    }

    pub fn badge(self) -> &'static str {
        match self {
            Lang::Tr => "TUR",
            Lang::En => "ENG",
        }
    }

    pub fn toggle(self) -> Self {
        match self {
            Lang::Tr => Lang::En,
            Lang::En => Lang::Tr,
        }
    }
}

/// Verilen `snake_case` `key` için aktif global dil indeksine göre etiketi döndürür.
pub fn ui_key(key: impl Into<SharedString>) -> SharedString {
    let raw: SharedString = key.into();
    let resolved = tr(raw.as_ref());
    if resolved == raw.as_ref() {
        raw
    } else {
        SharedString::from(resolved.to_string())
    }
}

use dictator_core::UiLanguage;

pub fn tr<'a>(lang: UiLanguage, ru: &'a str, en: &'a str) -> &'a str {
    match lang {
        UiLanguage::Ru => ru,
        UiLanguage::En => en,
    }
}

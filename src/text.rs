use unicode_normalization::char::canonical_combining_class;
use unicode_normalization::UnicodeNormalization;

pub const LETTERS: &str = "ءآأؤإئابةتثجحخدذرزسشصضطظعغفقكلمنهوىي";
pub const STOPS: &str = "،؛:.؟";
pub const POINTS: &str = "،؛:.؟()[]«»/";
pub const HAMZAS: [char; 3] = ['\u{653}', '\u{654}', '\u{655}'];

pub fn letter(c: char) -> bool {
    matches!(c, '\u{621}'..='\u{63a}' | '\u{641}'..='\u{64a}')
}

pub fn combining(c: char) -> bool {
    canonical_combining_class(c) != 0
}

pub fn is_mark(text: &str) -> bool {
    !text.is_empty() && text.chars().all(combining)
}

pub fn digit(c: char) -> bool {
    value(c).is_some() || matches!(c, '²' | '³' | '¹' | '⁰' | '⁴'..='⁹' | '₀'..='₉')
}

pub fn value(c: char) -> Option<u32> {
    match c {
        '0'..='9' => Some(c as u32 - '0' as u32),
        '٠'..='٩' => Some(c as u32 - '٠' as u32),
        '۰'..='۹' => Some(c as u32 - '۰' as u32),
        _ => None,
    }
}

pub fn digits_only(text: &str) -> bool {
    !text.is_empty() && text.chars().all(digit)
}

pub fn arabic(text: &str) -> bool {
    text.chars().any(|c| matches!(c, '\u{620}'..='\u{64a}' | '\u{fb50}'..='\u{fefc}' | '\u{660}' | '\u{66e}' | '\u{66f}'))
        && !digits_only(text)
}

pub fn latin(text: &str) -> bool {
    text.chars().any(|c| c < '\u{250}' && c.is_alphabetic())
}

pub fn plain(text: &str) -> String {
    text.nfkc().filter(|c| *c != '\u{640}' && !combining(*c)).collect()
}

pub fn compose(text: &str) -> String {
    if text.contains(HAMZAS) {
        text.nfc().collect()
    } else {
        text.to_string()
    }
}

pub fn simple(text: &str) -> String {
    let found: String = text.nfkc().collect();
    match found.as_str() {
        "\u{66e}" | "\u{66f}" | "\u{6a1}" | "\u{6ba}" | "\0" => String::new(),
        "\u{6cc}" => "ى".into(),
        "\u{6d5}" | "\u{6be}" | "\u{6c1}" => "ه".into(),
        "\u{6a9}" => "ك".into(),
        _ => found,
    }
}

pub fn letters_of(text: &str) -> String {
    plain(text).chars().filter(|c| letter(*c)).collect()
}

pub fn backwards(text: &str) -> String {
    text.chars().rev().collect()
}

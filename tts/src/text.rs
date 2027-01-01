//! Зводить довільний текст чату до літер, які знає українська модель.

use unicode_normalization::UnicodeNormalization;

use crate::numbers;

const LETTERS: &str = "абвгґдеєжзиіїйклмнопрстуфхцчшщьюя";

/// Сполучення перед окремими літерами: порядок важливий.
const LATIN: [(&str, &str); 46] = [
    ("shch", "щ"),
    ("sch", "ш"),
    ("sh", "ш"),
    ("ch", "ч"),
    ("zh", "ж"),
    ("kh", "х"),
    ("ts", "ц"),
    ("th", "т"),
    ("ph", "ф"),
    ("ck", "к"),
    ("qu", "кв"),
    ("oo", "у"),
    ("ee", "і"),
    ("ya", "я"),
    ("yu", "ю"),
    ("ye", "є"),
    ("yi", "ї"),
    ("ce", "се"),
    ("ci", "сі"),
    ("cy", "сі"),
    ("a", "а"),
    ("b", "б"),
    ("c", "к"),
    ("d", "д"),
    ("e", "е"),
    ("f", "ф"),
    ("g", "ґ"),
    ("h", "х"),
    ("i", "і"),
    ("j", "дж"),
    ("k", "к"),
    ("l", "л"),
    ("m", "м"),
    ("n", "н"),
    ("o", "о"),
    ("p", "п"),
    ("q", "к"),
    ("r", "р"),
    ("s", "с"),
    ("t", "т"),
    ("u", "у"),
    ("v", "в"),
    ("w", "в"),
    ("x", "кс"),
    ("y", "і"),
    ("z", "з"),
];

/// Скорочення, які транслітерація зіпсувала б.
const WORDS: [(&str, &str); 14] = [
    ("gg", "джі джі"),
    ("wp", "дабл ю пі"),
    ("lol", "лол"),
    ("omg", "о май ґад"),
    ("afk", "афк"),
    ("tts", "ті ті ес"),
    ("pvp", "пі ві пі"),
    ("pve", "пі ві і"),
    ("fps", "еф пі ес"),
    ("twitch", "твіч"),
    ("youtube", "ютуб"),
    ("discord", "діскорд"),
    ("steam", "стім"),
    ("ok", "окей"),
];

/// Порожній результат означає, що читати нічого.
pub fn normalize(text: &str) -> String {
    let mut out = String::new();
    for token in text.split_whitespace() {
        out.push(' ');
        if is_link(token) {
            out.push_str("посилання")
        } else {
            push_token(&mut out, token)
        }
    }
    tidy(&out)
}

fn is_link(token: &str) -> bool {
    let token = token.to_lowercase();
    if token.contains("://") || token.starts_with("www.") {
        return true;
    }
    // example.com/шлях, але не «привіт.як» чи «3.5».
    let host = token.split('/').next().unwrap_or_default();
    host.rsplit_once('.').is_some_and(|(name, zone)| {
        !name.is_empty()
            && (2..=6).contains(&zone.len())
            && zone.chars().all(|c| c.is_ascii_alphabetic())
            && name.chars().all(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '.'))
    })
}

fn push_token(out: &mut String, token: &str) {
    // NFKC перетворює декоративні літери на звичайні.
    let chars: Vec<char> = token.nfkc().flat_map(char::to_lowercase).collect();
    let mut at = 0;
    while at < chars.len() {
        let c = chars[at];
        let run = |check: fn(&char) -> bool| chars[at..].iter().take_while(|c| check(c)).count();
        if c.is_ascii_digit() {
            let len = run(char::is_ascii_digit);
            let digits: String = chars[at..at + len].iter().collect();
            out.push_str(&format!(" {} ", numbers::in_words(&digits)));
            at += len;
        } else if c.is_ascii_alphabetic() {
            let len = run(char::is_ascii_alphabetic);
            let word: String = chars[at..at + len].iter().collect();
            push_latin(out, &word);
            at += len;
        } else {
            push_char(out, c);
            at += 1;
        }
    }
}

fn push_latin(out: &mut String, word: &str) {
    if let Some((_, spoken)) = WORDS.iter().find(|(latin, _)| *latin == word) {
        return out.push_str(spoken);
    }
    let mut rest = word;
    while let Some((latin, letters)) = LATIN.iter().find(|(latin, _)| rest.starts_with(latin)) {
        out.push_str(letters);
        rest = &rest[latin.len()..];
    }
}

fn push_char(out: &mut String, c: char) {
    match c {
        c if LETTERS.contains(c) => out.push(c),
        '.' | ',' | '!' | '?' | ':' | ';' | '-' => out.push(c),
        '\'' | '’' | 'ʼ' | '`' => out.push('\''),
        '…' => out.push('.'),
        '–' | '—' => out.push('-'),
        'ы' => out.push('и'),
        'э' => out.push('е'),
        'ё' => out.push_str("йо"),
        'ъ' => out.push('\''),
        '%' => out.push_str(" відсотків "),
        '+' => out.push_str(" плюс "),
        '=' => out.push_str(" дорівнює "),
        '&' => out.push_str(" і "),
        '$' => out.push_str(" доларів "),
        '€' => out.push_str(" євро "),
        '₴' => out.push_str(" гривень "),
        '№' => out.push_str(" номер "),
        '@' | '#' => {}
        // Емодзі та решта знаків розділяють слова.
        _ => out.push(' '),
    }
}

/// Прибирає зайві пробіли, «ааааа» та «!!!!!».
fn tidy(text: &str) -> String {
    let mut out = String::new();
    for word in text.split_whitespace() {
        let mut clean = String::new();
        let mut same = 0;
        for c in word.chars() {
            same = if clean.ends_with(c) { same + 1 } else { 0 };
            if same < if c.is_alphabetic() { 2 } else { 1 } {
                clean.push(c);
            }
        }
        let lone_mark = !clean.chars().any(char::is_alphabetic);
        if !lone_mark && !out.is_empty() {
            out.push(' ');
        }
        // Знак, що лишився сам, приєднуємо до попереднього слова.
        if !lone_mark || out.ends_with(char::is_alphabetic) {
            out.push_str(&clean);
        }
    }
    if out.chars().any(char::is_alphabetic) { out } else { String::new() }
}

/// Обрізає на межі слова.
pub fn shorten(text: &str, max: usize) -> &str {
    let Some((end, _)) = text.char_indices().nth(max) else { return text };
    let cut = &text[..end];
    cut.rfind(char::is_whitespace).map_or(cut, |space| &cut[..space])
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn chat_text_becomes_readable() {
        for (raw, spoken) in [
            ("Привіт, як справи?", "привіт, як справи?"),
            ("П’ять УКРАЇНСЬКИХ їжаків", "п'ять українських їжаків"),
            ("дивись https://example.com/a?b=1 тут", "дивись посилання тут"),
            ("заходь на example.com/x", "заходь на посилання"),
            ("привіт.як ти", "привіт.як ти"),
            ("ааааааа!!!!!!", "аа!"),
            ("gg ez", "джі джі ез"),
            ("Shadow_Chef99", "шадов чеф дев'яносто дев'ять"),
            ("😂😂 топ 🔥", "топ"),
            ("100%", "сто відсотків"),
            ("привіт !", "привіт!"),
            ("это ёлка", "ето йолка"),
        ] {
            assert_eq!(normalize(raw), spoken, "{raw}");
        }
    }

    #[test]
    fn nothing_to_read_is_empty() {
        for raw in ["", "   ", "😂🔥", "!!! ???", "@#", "你好"] {
            assert_eq!(normalize(raw), "", "{raw}");
        }
    }

    #[test]
    fn output_has_only_known_letters() {
        let wild: String = (0x20..0x3000).filter_map(char::from_u32).collect();
        let spoken = normalize(&wild);
        assert!(spoken.chars().all(|c| LETTERS.contains(c) || " .,!?:;-'".contains(c)));
    }

    #[test]
    fn long_text_is_cut_between_words() {
        assert_eq!(shorten("один два три", 9), "один два");
        assert_eq!(shorten("один", 9), "один");
        assert_eq!(shorten("ааааааааааа", 3), "ааа");
    }
}

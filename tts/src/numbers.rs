//! Числа словами: голосова модель не знає цифр.

const ONES: [&str; 20] = [
    "нуль",
    "один",
    "два",
    "три",
    "чотири",
    "п'ять",
    "шість",
    "сім",
    "вісім",
    "дев'ять",
    "десять",
    "одинадцять",
    "дванадцять",
    "тринадцять",
    "чотирнадцять",
    "п'ятнадцять",
    "шістнадцять",
    "сімнадцять",
    "вісімнадцять",
    "дев'ятнадцять",
];
const TENS: [&str; 10] = [
    "",
    "",
    "двадцять",
    "тридцять",
    "сорок",
    "п'ятдесят",
    "шістдесят",
    "сімдесят",
    "вісімдесят",
    "дев'яносто",
];
const HUNDREDS: [&str; 10] = [
    "",
    "сто",
    "двісті",
    "триста",
    "чотириста",
    "п'ятсот",
    "шістсот",
    "сімсот",
    "вісімсот",
    "дев'ятсот",
];
const GROUPS: [[&str; 3]; 3] = [
    ["тисяча", "тисячі", "тисяч"],
    ["мільйон", "мільйони", "мільйонів"],
    ["мільярд", "мільярди", "мільярдів"],
];
/// Довші числа (телефони, ID) читаємо по цифрі.
const MAX_DIGITS: usize = 12;

pub fn in_words(digits: &str) -> String {
    let significant = digits.trim_start_matches('0');
    if digits.len() > MAX_DIGITS || (digits.len() > 1 && significant.len() != digits.len()) {
        let digit = |c: char| c.to_digit(10).map(|d| ONES[d as usize]);
        return digits.chars().filter_map(digit).collect::<Vec<_>>().join(" ");
    }
    let Ok(mut rest) = digits.parse::<u64>() else { return String::new() };
    if rest == 0 {
        return ONES[0].into();
    }
    let mut parts = vec![];
    let mut group = 0;
    while rest > 0 {
        let value = (rest % 1000) as usize;
        rest /= 1000;
        if value > 0 {
            let mut words = below_thousand(value, group == 1);
            if group > 0 {
                words.push(GROUPS[group - 1][plural(value)]);
            }
            parts.push(words.join(" "));
        }
        group += 1;
    }
    parts.reverse();
    parts.join(" ")
}

fn below_thousand(value: usize, feminine: bool) -> Vec<&'static str> {
    let (hundreds, rest) = (value / 100, value % 100);
    let (tens, ones) = if rest < 20 { (0, rest) } else { (rest / 10, rest % 10) };
    let one = match (ones, feminine) {
        (0, _) => "",
        (1, true) => "одна",
        (2, true) => "дві",
        _ => ONES[ones],
    };
    [HUNDREDS[hundreds], TENS[tens], one].into_iter().filter(|w| !w.is_empty()).collect()
}

fn plural(value: usize) -> usize {
    match (value % 100, value % 10) {
        (11..=14, _) => 2,
        (_, 1) => 0,
        (_, 2..=4) => 1,
        _ => 2,
    }
}

#[cfg(test)]
mod tests {
    use super::in_words;

    #[test]
    fn numbers_agree_with_ukrainian_grammar() {
        for (digits, words) in [
            ("0", "нуль"),
            ("14", "чотирнадцять"),
            ("21", "двадцять один"),
            ("105", "сто п'ять"),
            ("1000", "одна тисяча"),
            ("2022", "дві тисячі двадцять два"),
            ("11000", "одинадцять тисяч"),
            ("3000001", "три мільйони один"),
            ("007", "нуль нуль сім"),
            (
                "1234567890123",
                "один два три чотири п'ять шість сім вісім дев'ять нуль один два три",
            ),
        ] {
            assert_eq!(in_words(digits), words, "{digits}");
        }
    }
}

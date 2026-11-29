// SPDX-License-Identifier: GPL-3.0
// Copyright (C) 2026 caliberda (https://github.com/cesarkali)
// Port of FindOneTimeCode from Mac Island & Dock 3.4.0 (islandCopyCodes): the one-time code a
// notification brings, for its "Copiar código" button.

/// The words that name a one-time code, in lower case: a whole word, or also inside a longer one
/// (German's "Bestätigungscode").
const CODE_WORDS: &[(&str, bool)] = &[
    ("code", false), ("código", false), ("codigo", false), ("verification", false), ("one-time", false),
    ("one time", false), ("otp", true), ("pin", true), ("tan", true), ("2fa", true), ("verify", true),
    ("senha", true), ("clave", true), ("contraseña", true), ("verificação", false), ("verificacao", false),
    ("verificación", false), ("код", false), ("пароль", false), ("пин", true), ("mã", true),
    ("xác minh", false), ("xác thực", false), ("验证码", false), ("驗證碼", false), ("校验码", false),
    ("动态码", false), ("动态密码", false), ("确认码", false), ("安全码", false), ("コード", false),
    ("認証", false), ("確認番号", false), ("暗証番号", false), ("ワンタイム", false), ("パスコード", false),
];
/// Codes that aren't one-time codes, named right before or after the word.
const NOT_CODE_BEFORE: &[&str] = &[
    "bar", "post", "zip", "area", "postal", "promo", "country", "qr", "error", "status", "dress", "source",
    "discount", "coupon", "промо", "штрих",
];
const NOT_CODE_AFTER: &[&str] = &[" de barras", " postal", "-postal"];
const CURRENCY_SIGNS: &str = "$€£¥₽₫₩₹¢฿₺";
const CURRENCY_WORDS: &[&str] = &["usd", "eur", "brl", "vnd", "rub", "руб", "đ", "円", "元", "块"];
/// How far from the word the code may be (characters).
const WORD_REACH: usize = 40;

/// A letter of a script written with spaces between words: a code is never part of one.
fn letter(c: char) -> bool {
    let c = c as u32;
    (0x61..=0x7A).contains(&c) || (0x41..=0x5A).contains(&c)
        || ((0xC0..=0x24F).contains(&c) && c != 0xD7 && c != 0xF7)
        || (0x370..=0x52F).contains(&c) || (0x1E00..=0x1EFF).contains(&c)
}

/// A digit's value, as typed or full width.
fn digit(c: char) -> Option<u32> {
    match c {
        '0'..='9' => Some(c as u32 - '0' as u32),
        '\u{FF10}'..='\u{FF19}' => Some(c as u32 - 0xFF10),
        _ => None,
    }
}

fn starts_at(text: &[char], at: usize, word: &str) -> bool {
    let w: Vec<char> = word.chars().collect();
    at + w.len() <= text.len() && text[at..at + w.len()] == w[..]
}

fn ends_at(text: &[char], end: usize, word: &str) -> bool {
    let n = word.chars().count();
    end >= n && starts_at(text, end - n, word)
}

/// The one-time code in a notification's title or text, as its digits: 4 to 8 of them, alone or in
/// two or three groups of the same size split by a space or a dash ("123 456", "12-34-56"), at most
/// 40 characters from a word that names one (code, PIN, OTP, código, senha…). Never part of a word
/// or a longer number, a phone number, a price, a date, a time, a link or after "#"; a year only
/// when there's nothing else.
pub fn find(title: &str, text: &str) -> Option<String> {
    let all: Vec<char> = format!("{title}\n{text}").chars().collect();
    // One lower-case char per char, so positions match (the rare ones that grow keep their first).
    let lower: Vec<char> = all.iter().map(|c| c.to_lowercase().next().unwrap_or(*c)).collect();
    let n = all.len();
    let mut words = Vec::new();
    for (word, whole) in CODE_WORDS {
        let length = word.chars().count();
        for at in 0..n {
            if !starts_at(&lower, at, word) {
                continue;
            }
            let end = at + length;
            if *whole && ((at > 0 && letter(lower[at - 1])) || (end < n && letter(lower[end]))) {
                continue;
            }
            let start = if at > 0 && matches!(lower[at - 1], ' ' | '-') { at - 1 } else { at };
            let other = NOT_CODE_BEFORE.iter().any(|w| ends_at(&lower, start, w))
                || NOT_CODE_AFTER.iter().any(|w| starts_at(&lower, end, w));
            if !other {
                words.push((at, end));
            }
        }
    }
    if words.is_empty() {
        return None;
    }
    let mut best: Option<(usize, String)> = None;
    let mut i = 0;
    while i < n {
        if digit(all[i]).is_none() || (i > 0 && digit(all[i - 1]).is_some()) {
            i += 1;
            continue;
        }
        // Its digits, maybe in groups split by a space or a dash (the same each time).
        let start = i;
        let mut digits = String::new();
        let mut groups = Vec::new();
        let mut split = None;
        let mut end = i;
        loop {
            let mut k = end;
            while k < n && let Some(d) = digit(all[k]) {
                digits.push(char::from_digit(d, 10).unwrap_or('0'));
                k += 1;
            }
            groups.push(k - end);
            end = k;
            let mut next = k + 1;
            while next < n && digit(all[next]).is_some() {
                next += 1;
            }
            let joins = k < n && matches!(all[k], ' ' | '-' | '\u{A0}')
                && split.is_none_or(|s| s == all[k]) && next - (k + 1) >= 2;
            if !joins {
                break;
            }
            split = Some(all[k]);
            end = k + 1;
        }
        i = end;
        let mut fine = (4..=8).contains(&digits.len()) && groups.len() <= 3
            && groups.iter().all(|g| groups.len() == 1 || (*g == groups[0] && *g >= 2));
        let prior = if start > 0 { all[start - 1] } else { ' ' };
        let digit_before = start > 1 && digit(all[start - 2]).is_some();
        let following = if end < n { all[end] } else { ' ' };
        let digit_after = end + 1 < n && digit(all[end + 1]).is_some();
        if letter(prior) || letter(following) || "#№+/\\=&_@".contains(prior) || "/\\%@_".contains(following)
            || (".,:-".contains(prior) && digit_before) || (".,:-".contains(following) && digit_after)
        {
            fine = false;
        }
        // A price: its sign before or after (a space between), or its word after.
        let left = if start > 0 && all[start - 1] == ' ' { start - 1 } else { start };
        let right = if end < n && all[end] == ' ' { end + 1 } else { end };
        if (left > 0 && CURRENCY_SIGNS.contains(all[left - 1])) || (right < n && CURRENCY_SIGNS.contains(all[right]))
            || CURRENCY_WORDS.iter().any(|w| {
                let len = w.chars().count();
                starts_at(&lower, right, w) && (right + len >= n || !letter(lower[right + len]))
            })
        {
            fine = false;
        }
        // Inside a link or an e-mail address.
        let mut from = start;
        while from > 0 && !all[from - 1].is_whitespace() && (all[from - 1] as u32) < 0x3000 {
            from -= 1;
        }
        let mut to = end;
        while to < n && !all[to].is_whitespace() && (all[to] as u32) < 0x3000 {
            to += 1;
        }
        let piece: String = lower[from..to].iter().collect();
        if piece.contains("://") || piece.contains("www.") || piece.contains('@') {
            fine = false;
        }
        if !fine {
            continue;
        }
        let distance = words.iter()
            .map(|&(ws, we)| if start >= we { start - we } else if ws >= end { ws - end } else { 0 })
            .min().unwrap_or(usize::MAX);
        if distance > WORD_REACH {
            continue;
        }
        let year = digits.len() == 4 && groups.len() == 1 && (digits.starts_with("19") || digits.starts_with("20"));
        let score = distance + if year { 1000 } else { 0 };
        if best.as_ref().is_none_or(|(b, _)| score < *b) {
            best = Some((score, digits));
        }
    }
    best.map(|(_, code)| code)
}

#[cfg(test)]
mod tests {
    use super::find;

    #[test]
    fn finds_the_code_near_the_word_that_names_it() {
        assert_eq!(find("Nubank", "Seu código de verificação é 482913. Não compartilhe.").as_deref(), Some("482913"));
        assert_eq!(find("Google", "G-123456 is your Google verification code").as_deref(), Some("123456"));
        assert_eq!(find("Banco", "Código: 123 456").as_deref(), Some("123456"));
        assert_eq!(find("Steam", "Your login code is 12-34-56").as_deref(), Some("123456"));
        assert_eq!(find("Itaú", "Senha: 9087").as_deref(), Some("9087"));
        // The code over the year in the same text.
        assert_eq!(find("2FA", "Código 5521 válido até 2026").as_deref(), Some("5521"));
    }

    #[test]
    fn leaves_out_what_only_looks_like_a_code() {
        assert_eq!(find("WhatsApp", "Te ligo às 1830 amanhã"), None, "no word that names a code");
        assert_eq!(find("Loja", "Use o código promocional e pague R$ 1500"), None, "a price");
        assert_eq!(find("Correios", "CEP: código postal 01310100"), None, "a postal code");
        assert_eq!(find("Pedido", "Código do pedido #48291 enviado"), None, "an order number");
        assert_eq!(find("Login", "Code at https://x.com/c/482913"), None, "inside a link");
        assert_eq!(find("Ligação", "Código: ligue +55 11 91234-5678"), None, "a phone number");
        assert_eq!(find("Code", "Version 1.2.3456 shipped"), None, "part of a longer number");
    }
}

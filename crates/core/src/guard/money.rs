//! Amounts of money in a text.

use std::{collections::HashSet, sync::LazyLock};

use super::plain::{Token, fold_word};

/// The amount is due once in each of these.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Period;

/// Signs for currencies. A few of them are also something else, so they only count beside a number.
pub fn is_sign(letter: char) -> bool {
    matches!(
        letter,
        '$' | '¢' | '£' | '¤' | '¥' | '֏' | '؋' | '৲' | '৳' | '฿' | '៛' | '\u{20A0}'..='\u{20CF}' | '﷼'
    )
}

/// What stands beside a number and makes money of it: codes, and what people write instead.
const NAMES: &[&str] = &[
    // Codes
    "usd",
    "eur",
    "gbp",
    "chf",
    "jpy",
    "cny",
    "rmb",
    "inr",
    "aud",
    "cad",
    "nzd",
    "hkd",
    "sgd",
    "twd",
    "krw",
    "sek",
    "nok",
    "dkk",
    "isk",
    "pln",
    "czk",
    "huf",
    "ron",
    "bgn",
    "hrk",
    "rsd",
    "bam",
    "mkd",
    "uah",
    "rub",
    "byn",
    "gel",
    "amd",
    "azn",
    "kzt",
    "uzs",
    "ils",
    "aed",
    "sar",
    "qar",
    "kwd",
    "bhd",
    "omr",
    "jod",
    "lbp",
    "egp",
    "dzd",
    "tnd",
    "zar",
    "ngn",
    "kes",
    "ghs",
    "tzs",
    "ugx",
    "rwf",
    "etb",
    "xof",
    "xaf",
    "pkr",
    "bdt",
    "lkr",
    "npr",
    "mmk",
    "thb",
    "vnd",
    "idr",
    "myr",
    "php",
    "mxn",
    "brl",
    "ars",
    "clp",
    "cop",
    "uyu",
    "pyg",
    "ves",
    "crc",
    "gtq",
    "hnl",
    "nio",
    "dop",
    "jmd",
    "ttd",
    "irr",
    "btc",
    "eth",
    "usdt",
    "usdc",
    // Written out or cut short
    "euro",
    "euros",
    "dollar",
    "dollars",
    "bucks",
    "pound",
    "pounds",
    "quid",
    "rupee",
    "rupees",
    "yen",
    "yuan",
    "peso",
    "pesos",
    "reais",
    "kr",
    "kronor",
    "kroner",
    "krona",
    "kc",
    "zl",
    "zlotych",
    "ft",
    "forint",
    "lei",
    "leu",
    "лв",
    "leva",
    "руб",
    "р",
    "рублей",
    "рубля",
    "грн",
    "гривень",
    "тг",
    "тенге",
    "din",
    "дин",
    "ден",
    "tl",
    "lira",
    "rs",
    "rp",
    "rm",
    "dh",
    "dhs",
    "sr",
    "qr",
    "kd",
    "bd",
    "ksh",
    "kes",
    "tsh",
    "ush",
    "gh",
    "cfa",
    "fcfa",
    "birr",
    "naira",
    "rand",
    "taka",
    "tk",
    "baht",
    "บาท",
    "dong",
    "vnđ",
    "円",
    "元",
    "块",
    "圓",
    "원",
    "원",
    "रुपये",
    "रु",
    "টাকা",
    "ευρω",
    "ש",
    "שח",
    "ر",
    "ريال",
    "درهم",
    "جنيه",
    "دينار",
    "تومان",
    "ریال",
    "روپے",
    "bitcoin",
    "satoshi",
];

/// What stands before a sign to say whose it is: `US$`, `R$`, `NT$`.
const BEFORE_SIGN: &[&str] = &[
    "us", "a", "au", "c", "ca", "hk", "nz", "s", "sg", "r", "nt", "mx", "rd", "ar", "cl", "co", "j", "tt",
    "b", "z",
];

const PER: &[&str] = &[
    "per", "a", "an", "each", "every", "pro", "je", "par", "al", "por", "a", "au", "la", "cada", "ogni",
    "alla", "na", "za", "w", "в", "на", "за", "i", "om", "ved", "ke", "bir", "der", "den", "in", "im", "the",
    "first",
];

const PERIODS: &[&str] = &[
    "day",
    "days",
    "week",
    "weeks",
    "wk",
    "month",
    "months",
    "monthly",
    "mo",
    "mth",
    "year",
    "years",
    "yearly",
    "annually",
    "yr",
    "tag",
    "woche",
    "monat",
    "monatlich",
    "jahr",
    "jahrlich",
    "jour",
    "semaine",
    "mois",
    "an",
    "dia",
    "semana",
    "mes",
    "ano",
    "giorno",
    "settimana",
    "mese",
    "anno",
    "maand",
    "jaar",
    "week",
    "vecka",
    "manad",
    "ar",
    "uke",
    "maned",
    "viikko",
    "kuukausi",
    "kk",
    "vuosi",
    "miesiac",
    "mies",
    "mc",
    "rok",
    "mesic",
    "tyden",
    "honap",
    "ev",
    "luna",
    "saptamana",
    "месяц",
    "мес",
    "год",
    "неделя",
    "неделю",
    "місяць",
    "рік",
    "месец",
    "ημερα",
    "μηνα",
    "ετος",
    "ay",
    "yil",
    "hafta",
    "شهر",
    "شهريا",
    "سنة",
    "أسبوع",
    "חודש",
    "שנה",
    "महीना",
    "माह",
    "साल",
    "bulan",
    "tahun",
    "bln",
    "thang",
    "nam",
    "เดือน",
    "ปี",
    "月",
    "年",
    "週",
    "周",
    "日",
    "월",
    "년",
    "개월",
];

/// Periods that stand before the amount.
const FIRST_PERIODS: &[&str] = &["월", "月", "月額", "年", "每月", "毎月"];

struct Words {
    names: HashSet<String>,
    per: HashSet<String>,
    periods: HashSet<String>,
    first_periods: HashSet<String>,
}

static WORDS: LazyLock<Words> = LazyLock::new(|| {
    // The lists are written as people write; texts arrive taken apart, `월` as three letters.
    let set = |words: &[&str]| words.iter().map(|word| fold_word(word)).collect();
    Words { names: set(NAMES), per: set(PER), periods: set(PERIODS), first_periods: set(FIRST_PERIODS) }
});

fn is_name(word: &str) -> bool {
    WORDS.names.contains(word)
}

fn is_period(word: &str) -> bool {
    WORDS.periods.contains(word)
}

/// How many tokens belong to an amount that begins here. A name of a currency that stands before the number has
/// been read as a word already, and is taken back.
pub fn amount_at(tokens: &[Token], at: usize, words: &mut Vec<&str>) -> Option<(usize, Option<Period>)> {
    let gap = |at: usize| at + usize::from(tokens.get(at) == Some(&Token::Gap));
    let mut end;
    match &tokens[at] {
        // `£ 24.00`
        Token::Sign(_) => {
            end = gap(at + 1);
            if !matches!(tokens.get(end), Some(Token::Number(_))) {
                return None;
            }
            end += 1;
            if at > 0 && matches!(&tokens[at - 1], Token::Word(word) if BEFORE_SIGN.contains(&word.as_str()))
            {
                words.pop();
            }
        }
        Token::Number(number) => {
            // `24.00 £`, `24.00 GBP`, `24,– €`
            let next = gap(at + 1);
            let before = words.last().copied().filter(|word| is_name(word));
            match tokens.get(next) {
                Some(Token::Sign(_)) => end = next + 1,
                Some(Token::Word(word)) if is_name(word) || is_dong(number, word) => end = next + 1,
                // `GBP 24.00`
                _ if before.is_some() && preceded_by_word(tokens, at) => {
                    words.pop();
                    end = at + 1;
                }
                _ => return None,
            }
        }
        _ => return None,
    }
    let period = period_at(tokens, end).or_else(|| {
        // `月 980円`, `월 9,900원`
        let before = words.last().copied()?;
        (preceded_by_word(tokens, at) && WORDS.first_periods.contains(before)).then_some(Period)
    });
    Some((end - at, period))
}

/// `199.000 đ`: the letter alone could mean days, so there have to be thousands before it.
fn is_dong(number: &str, word: &str) -> bool {
    word == "d" && number.contains('.') && number.len() >= 5
}

fn preceded_by_word(tokens: &[Token], at: usize) -> bool {
    match at.checked_sub(1).and_then(|before| tokens.get(before)) {
        Some(Token::Word(_)) => true,
        Some(Token::Gap) => matches!(at.checked_sub(2).and_then(|b| tokens.get(b)), Some(Token::Word(_))),
        _ => false,
    }
}

/// `/month`, ` per month`, ` a month`, `/mo.`
fn period_at(tokens: &[Token], mut at: usize) -> Option<Period> {
    for _ in 0..4 {
        match tokens.get(at)? {
            Token::Gap | Token::Slash => {}
            Token::Word(word) if is_period(word) => return Some(Period),
            Token::Word(word) if WORDS.per.contains(word.as_str()) => {}
            Token::Word(_) | Token::Number(_) | Token::Sign(_) => return None,
        }
        at += 1;
    }
    None
}

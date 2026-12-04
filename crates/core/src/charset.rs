//! The characters a bitmap font carries: presets, ranges, digits, separators, extra characters,
//! A–Z for ISO codes, and each locale's figure characters and currency symbols.
//!
//! FontsCraft asks the browser's `Intl` for the locale parts; here they come from `data/intl.tsv`,
//! which `oracle/run.mjs` writes from Node's `Intl`. A locale outside that table falls back to its
//! language (`de-AT` → `de`) and is skipped when that is missing too.

use std::collections::BTreeSet;
use std::sync::OnceLock;

use crate::settings::{CharsetSettings, CurrencyMode, Preset};

const DIGITS: &str = "0123456789";
const SEPARATORS: &str = " .,-+−()/";
/// No-break spaces and direction marks that `Intl` puts into formatted numbers; never drawn.
const INVISIBLE: [char; 5] = ['\u{a0}', '\u{202f}', '\u{200e}', '\u{200f}', '\u{61c}'];

pub fn preset(id: Preset) -> Vec<u32> {
    match id {
        Preset::Ascii => (0x20..=0x7e).collect(),
        Preset::Latin1 => (0xa0..=0xff).collect(),
        Preset::LatinExtA => (0x100..=0x17f).collect(),
        Preset::Turkish => "ÇçĞğİıÖöŞşÜü".chars().map(u32::from).collect(),
        Preset::Cyrillic => (0x400..=0x45f).collect(),
        Preset::Greek => (0x391..=0x3a1).chain(0x3a3..=0x3a9).chain(0x3b1..=0x3c9).collect(),
    }
}

fn hex_of(token: &str) -> Option<(u32, &str)> {
    let lower = token.to_ascii_lowercase();
    let skip = if lower.starts_with("u+") || lower.starts_with("0x") { 2 } else { 0 };
    let rest = token.get(skip..)?;
    let len = rest.bytes().take_while(u8::is_ascii_hexdigit).count();
    if len == 0 || len > 6 {
        return None;
    }
    let value = u32::from_str_radix(rest.get(..len)?, 16).ok()?;
    Some((value, rest.get(len..)?))
}

/// Parses `U+0020-007E, U+00A9, 0x41-0x5A` style ranges; `None` when a token is not a range.
pub fn parse_ranges(text: &str) -> Option<Vec<u32>> {
    let mut result = Vec::new();
    for token in parse_list(text) {
        let (from, rest) = hex_of(token)?;
        let to = match rest {
            "" => from,
            _ => {
                let (to, rest) = hex_of(rest.strip_prefix('-')?)?;
                if !rest.is_empty() {
                    return None;
                }
                to
            }
        };
        if to < from || to > 0x10ffff || to - from > 0xffff {
            return None;
        }
        result.extend(from..=to);
    }
    Some(result)
}

pub fn parse_list(text: &str) -> impl Iterator<Item = &str> {
    text.split(|c: char| c.is_whitespace() || c == ',').filter(|item| !item.is_empty())
}

/// A currency symbol and the indices of the locales that write it.
type Symbol = (String, Vec<usize>);

struct Intl {
    /// Locale and its figure characters: digits, group and decimal signs, minus.
    locales: Vec<(String, String)>,
    /// Currency code and its symbols.
    currencies: Vec<(String, Vec<Symbol>)>,
}

fn intl() -> &'static Intl {
    static TABLE: OnceLock<Intl> = OnceLock::new();
    TABLE.get_or_init(|| {
        let mut table = Intl { locales: Vec::new(), currencies: Vec::new() };
        for line in include_str!("../data/intl.tsv").lines() {
            let mut fields = line.split('\t');
            match (fields.next(), fields.next()) {
                (Some("L"), Some(locale)) => table.locales.push((locale.into(), fields.next().unwrap_or_default().into())),
                (Some("C"), Some(code)) => {
                    let symbols = fields
                        .filter_map(|field| field.rsplit_once('='))
                        .map(|(symbol, locales)| {
                            let indices =
                                locales.split(' ').filter_map(|locale| table.locales.iter().position(|(known, _)| known == locale)).collect();
                            (symbol.to_string(), indices)
                        })
                        .collect();
                    table.currencies.push((code.into(), symbols));
                }
                _ => {}
            }
        }
        table
    })
}

/// The table's locale for a typed one: exact (any case), else its language.
fn locale_index(locale: &str) -> Option<usize> {
    let locales = &intl().locales;
    let find = |wanted: &str| locales.iter().position(|(known, _)| known.eq_ignore_ascii_case(wanted));
    find(locale).or_else(|| locale.split(['-', '_']).next().and_then(find))
}

/// Every ISO 4217 code the table knows.
pub fn known_currencies() -> impl Iterator<Item = &'static str> {
    intl().currencies.iter().map(|(code, _)| code.as_str())
}

pub fn known_locales() -> impl Iterator<Item = &'static str> {
    intl().locales.iter().map(|(locale, _)| locale.as_str())
}

/// The symbol a locale writes for a currency (`€`, `US$`, `₺`). A well-formed code the table does
/// not know is written as itself, as `Intl` does.
fn symbol_of(currency: &str, locale: usize) -> String {
    match intl().currencies.iter().find(|(code, _)| code == currency) {
        Some((_, symbols)) => symbols.iter().find(|(_, locales)| locales.contains(&locale)).map(|(symbol, _)| symbol.clone()).unwrap_or_default(),
        None => currency.into(),
    }
}

fn currency_codes(settings: &CharsetSettings) -> Vec<String> {
    let codes: Vec<String> = match settings.currencies {
        CurrencyMode::None => Vec::new(),
        CurrencyMode::All => known_currencies().map(str::to_string).collect(),
        CurrencyMode::List => parse_list(&settings.currency_list)
            .map(str::to_uppercase)
            .filter(|code| code.len() == 3 && code.bytes().all(|byte| byte.is_ascii_uppercase()))
            .collect(),
    };
    let mut unique = Vec::with_capacity(codes.len());
    for code in codes {
        if !unique.contains(&code) {
            unique.push(code);
        }
    }
    unique
}

/// The symbols of each currency by the locale typed in the settings, in the order they were asked for.
pub type Currencies = Vec<(String, Vec<(String, String)>)>;

#[derive(Debug, Clone, PartialEq)]
pub struct ResolvedCharset {
    /// Sorted and unique; always holds the space.
    pub code_points: Vec<u32>,
    pub currencies: Currencies,
}

/// Every code point the font should carry, de-duplicated and sorted.
pub fn resolve_charset(settings: &CharsetSettings) -> ResolvedCharset {
    let mut set = BTreeSet::from([0x20]);
    let mut add = |text: &str| set.extend(text.chars().filter(|c| !INVISIBLE.contains(c)).map(u32::from).filter(|&code| code >= 0x20));
    if settings.digits {
        add(DIGITS);
    }
    if settings.separators {
        add(SEPARATORS);
    }
    add(&settings.chars);
    if settings.iso_letters {
        add("ABCDEFGHIJKLMNOPQRSTUVWXYZ");
    }
    let mut locales: Vec<(&str, usize)> = Vec::new();
    for locale in parse_list(&settings.locales) {
        if let Some(index) = locale_index(locale)
            && !locales.iter().any(|(known, _)| *known == locale)
        {
            locales.push((locale, index));
        }
    }
    if settings.separators {
        for &(_, index) in &locales {
            add(&intl().locales[index].1);
        }
    }
    let mut currencies = Vec::new();
    for code in currency_codes(settings) {
        let by_locale: Vec<(String, String)> =
            locales.iter().map(|&(locale, index)| (locale.to_string(), symbol_of(&code, index))).filter(|(_, symbol)| !symbol.is_empty()).collect();
        for (_, symbol) in &by_locale {
            add(symbol);
        }
        currencies.push((code, by_locale));
    }
    for id in &settings.presets {
        set.extend(preset(*id));
    }
    if let Some(ranges) = parse_ranges(&settings.ranges) {
        set.extend(ranges);
    }
    ResolvedCharset { code_points: set.into_iter().collect(), currencies }
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct CurrencyReport {
    /// Drawable in every locale.
    pub symbol: Vec<String>,
    /// Drawable in some locales; the others fall back to the ISO code.
    pub partial: Vec<String>,
    /// Never drawable; always written as the ISO code.
    pub iso: Vec<String>,
}

pub fn currency_report(currencies: &Currencies, drawable: impl Fn(u32) -> bool) -> CurrencyReport {
    let mut report = CurrencyReport::default();
    for (code, by_locale) in currencies {
        let ok = by_locale.iter().filter(|(_, symbol)| symbol.chars().all(|c| drawable(u32::from(c)))).count();
        if !by_locale.is_empty() && ok == by_locale.len() {
            report.symbol.push(code.clone());
        } else if ok > 0 {
            report.partial.push(code.clone());
        } else {
            report.iso.push(code.clone());
        }
    }
    report
}

/// `U+0041`.
pub fn hex(code_point: u32) -> String {
    format!("U+{code_point:04X}")
}

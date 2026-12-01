const span = (from: number, to: number) => Array.from({ length: to - from + 1 }, (_, index) => from + index);
const chars = (text: string) => Array.from(text, char => char.codePointAt(0)!);

export const presetIds = ['ascii', 'latin-1', 'latin-ext-a', 'turkish', 'cyrillic', 'greek'] as const;
export type PresetId = (typeof presetIds)[number];

export const presets: Record<PresetId, number[]> = {
  ascii: span(0x20, 0x7e),
  'latin-1': span(0xa0, 0xff),
  'latin-ext-a': span(0x100, 0x17f),
  turkish: chars('ÇçĞğİıÖöŞşÜü'),
  cyrillic: span(0x400, 0x45f),
  greek: [...span(0x391, 0x3a1), ...span(0x3a3, 0x3a9), ...span(0x3b1, 0x3c9)],
};

/** The locales whose number and currency formatting the charset covers by default. */
export const studioLocales = [
  'bg', 'cs', 'da', 'de', 'el', 'en', 'es', 'fi', 'fr', 'hr', 'hu', 'id', 'it', 'ja', 'ko', 'lt',
  'lv', 'nl', 'no', 'pl', 'pt', 'pt-PT', 'ro', 'ru', 'sk', 'sl', 'sv', 'th', 'tr', 'uk', 'vi', 'zh',
];

const DIGITS = '0123456789';
const SEPARATORS = ' .,-+−()/';
/** No-break spaces and direction marks that Intl puts into formatted numbers; never drawn. */
const INVISIBLE = /[  ‎‏؜]/g;

/** Parses `U+0020-007E, U+00A9, 0x41-0x5A` style ranges. Returns null when a token is not a range. */
export function parseRanges(text: string): number[] | null {
  const result: number[] = [];
  for (const token of text.split(/[\s,]+/).filter(Boolean)) {
    const match = token.match(/^(?:u\+|0x)?([0-9a-f]{1,6})(?:-(?:u\+|0x)?([0-9a-f]{1,6}))?$/i);
    if (!match) return null;
    const from = parseInt(match[1], 16);
    const to = match[2] ? parseInt(match[2], 16) : from;
    if (to < from || to > 0x10ffff || to - from > 0xffff) return null;
    result.push(...span(from, to));
  }
  return result;
}

export const parseList = (text: string) => text.split(/[\s,]+/).map(item => item.trim()).filter(Boolean);

function validLocales(text: string) {
  return parseList(text).filter(locale => {
    try { return Intl.NumberFormat.supportedLocalesOf(locale).length > 0; } catch { return false; }
  });
}

function currencyCodes(mode: 'none' | 'all' | 'list', list: string): string[] {
  if (mode === 'none') return [];
  if (mode === 'list') return parseList(list).map(code => code.toUpperCase()).filter(code => /^[A-Z]{3}$/.test(code));
  try { return Intl.supportedValuesOf('currency'); } catch { return []; }
}

/** The symbol each locale writes for a currency, e.g. `€`, `US$`, `₺`. */
function symbolOf(currency: string, locale: string) {
  try {
    return new Intl.NumberFormat(locale, { style: 'currency', currency, currencyDisplay: 'narrowSymbol' })
      .formatToParts(1).find(part => part.type === 'currency')?.value.replace(INVISIBLE, '') ?? '';
  } catch {
    return '';
  }
}

export interface CharsetInput {
  presets: readonly PresetId[];
  ranges: string;
  chars: string;
  digits: boolean;
  separators: boolean;
  isoLetters: boolean;
  currencies: 'none' | 'all' | 'list';
  currencyList: string;
  locales: string;
}

/**
 * Every code point the font should carry, de-duplicated and sorted:
 * presets and ranges, digits, separators, a space (always), extra characters, A–Z for ISO codes,
 * each locale's figure characters (its digits, group and decimal signs, minus) and the currency symbols.
 */
export function resolveCharset(input: CharsetInput) {
  // Walking every currency × locale through Intl is slow; settings repeat while styling.
  const key = JSON.stringify(input);
  const cached = resolved.get(key);
  if (cached) return cached;
  const result = resolveUncached(input);
  resolved.set(key, result);
  if (resolved.size > 16) resolved.delete(resolved.keys().next().value!);
  return result;
}

const resolved = new Map<string, { codePoints: number[]; currencies: Map<string, Map<string, string>> }>();

function resolveUncached(input: CharsetInput) {
  const set = new Set<number>([0x20]);
  const add = (text: string) => { for (const codePoint of chars(text.replace(INVISIBLE, ''))) if (codePoint >= 0x20) set.add(codePoint); };
  for (const id of input.presets) for (const codePoint of presets[id]) set.add(codePoint);
  for (const codePoint of parseRanges(input.ranges) ?? []) set.add(codePoint);
  if (input.digits) add(DIGITS);
  if (input.separators) add(SEPARATORS);
  add(input.chars);
  if (input.isoLetters) add('ABCDEFGHIJKLMNOPQRSTUVWXYZ');
  const locales = validLocales(input.locales);
  if (input.separators) {
    for (const locale of locales) {
      const parts = new Intl.NumberFormat(locale, { style: 'currency', currency: 'EUR', currencyDisplay: 'code' }).formatToParts(-1234567.89);
      for (const part of parts) if (part.type !== 'currency') add(part.value);
    }
  }
  const currencies = new Map<string, Map<string, string>>();
  for (const currency of currencyCodes(input.currencies, input.currencyList)) {
    const byLocale = new Map<string, string>();
    for (const locale of locales) {
      const symbol = symbolOf(currency, locale);
      if (symbol) byLocale.set(locale, symbol);
    }
    currencies.set(currency, byLocale);
    for (const symbol of byLocale.values()) add(symbol);
  }
  return { codePoints: [...set].sort((a, b) => a - b), currencies };
}

export interface CurrencyReport {
  /** Drawable in every locale. */
  symbol: string[];
  /** Drawable in some locales; the others fall back to the ISO code. */
  partial: string[];
  /** Never drawable; always written as the ISO code. */
  iso: string[];
}

export function currencyReport(currencies: Map<string, Map<string, string>>, drawable: (codePoint: number) => boolean): CurrencyReport {
  const report: CurrencyReport = { symbol: [], partial: [], iso: [] };
  const canDraw = (symbol: string) => chars(symbol).every(drawable);
  for (const [code, byLocale] of currencies) {
    const symbols = [...byLocale.values()];
    const ok = symbols.filter(canDraw).length;
    if (symbols.length && ok === symbols.length) report.symbol.push(code);
    else if (ok > 0) report.partial.push(code);
    else report.iso.push(code);
  }
  return report;
}

export const hex = (codePoint: number) => 'U+' + codePoint.toString(16).toUpperCase().padStart(4, '0');

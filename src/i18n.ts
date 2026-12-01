import { createContext, useContext } from 'react';
import en from './locales/en.json';
import tr from './locales/tr.json';

export type MessageKey = keyof typeof en;
export type Locale = 'en' | 'tr';

const catalogs: Record<Locale, Record<MessageKey, string>> = { en, tr };

export function translator(locale: Locale) {
  return (key: MessageKey, values: Record<string, string | number> = {}) =>
    catalogs[locale][key].replace(/\{(\w+)\}/g, (match, name: string) => String(values[name] ?? match));
}

export type Translate = ReturnType<typeof translator>;

export const I18n = createContext<Translate>(translator('en'));
export const useT = () => useContext(I18n);

export const initialLocale = (): Locale => (navigator.language.toLowerCase().startsWith('tr') ? 'tr' : 'en');

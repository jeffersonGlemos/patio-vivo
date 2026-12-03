import { usePage } from '@inertiajs/react';
import { useEffect, useState } from 'react';
import { create } from 'zustand';

/** Texts the server stores to be read later: a translation key with parameters, or plain text. */
export type Text = string | { key: string; params?: Record<string, Text> };

export type Locale = 'pt_BR' | 'en';
export type Lines = Record<string, string>;
export type Params = Record<string, Text | number>;

const INTL: Record<Locale, string> = { pt_BR: 'pt-BR', en: 'en-US' };

export interface I18n {
    locale: Locale;
    /** BCP 47 tag for `Intl` and `<html lang>`. */
    tag: string;
    /** Translates a key, filling `:name` placeholders; an unknown key comes back as is. */
    t: (key: string, params?: Params) => string;
    /** Renders a stored text: a phrase is translated, a plain string that is a key too. */
    tx: (text: Text | null | undefined) => string;
    number: (value: number, digits?: number) => string;
    time: (ms: number) => string;
}

export function makeI18n(locale: Locale, lines: Lines): I18n {
    const tag = INTL[locale] ?? 'pt-BR';
    const formats = new Map<number, Intl.NumberFormat>();
    const clock = new Intl.DateTimeFormat(tag, { hour: '2-digit', minute: '2-digit' });

    const render = (text: Text | number | null | undefined): string => {
        if (text === null || text === undefined) return '';
        if (typeof text === 'number') return number(text);
        if (typeof text === 'string') return lines[text] ?? text;
        return t(text.key, text.params);
    };

    const t = (key: string, params?: Params): string => {
        let line = lines[key] ?? key;
        if (!params) return line;
        // Longest names first, so `:dock` doesn't eat the start of `:docks`.
        for (const name of Object.keys(params).sort((a, b) => b.length - a.length)) {
            line = line.replaceAll(`:${name}`, render(params[name]));
        }
        return line;
    };

    const number = (value: number, digits = 0): string => {
        let format = formats.get(digits);
        if (!format) {
            format = new Intl.NumberFormat(tag, { maximumFractionDigits: digits });
            formats.set(digits, format);
        }
        return format.format(value);
    };

    return { locale, tag, t, tx: render, number, time: (ms) => clock.format(ms) };
}

interface LangState {
    i18n: I18n;
    setLang: (locale: Locale, lines: Lines) => void;
}

export const useLang = create<LangState>()((set) => ({
    i18n: makeI18n('pt_BR', {}),
    setLang: (locale, lines) => {
        if (typeof document !== 'undefined') document.documentElement.lang = INTL[locale] ?? 'pt-BR';
        set({ i18n: makeI18n(locale, lines) });
    },
}));

/** The active language's helpers; works inside the 3D canvas too, where React context doesn't reach. */
export const useI18n = (): I18n => useLang((state) => state.i18n);

function syncLang(props: Record<string, unknown>) {
    const { locale, translations } = props as { locale?: Locale; translations?: Lines };
    if (locale && translations) useLang.getState().setLang(locale, translations);
}

/**
 * For page components: adopts the language the server sent with the page, before the first paint
 * and again whenever it changes, then returns the helpers like `useI18n`.
 */
export function usePageI18n(): I18n {
    const props = usePage().props as Record<string, unknown>;
    useState(() => syncLang(props));
    useEffect(() => syncLang(props), [props.locale, props.translations]);

    return useI18n();
}

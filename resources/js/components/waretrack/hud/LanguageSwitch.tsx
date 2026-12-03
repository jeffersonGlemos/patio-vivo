import { router } from '@inertiajs/react';
import { Languages } from 'lucide-react';

import { type Locale, useI18n } from '../../../lib/i18n';

const LOCALES: { locale: Locale; label: string }[] = [
    { locale: 'pt_BR', label: 'PT' },
    { locale: 'en', label: 'EN' },
];

/** Switches this visitor's language; the server keeps it in the session and resends the phrases. */
export function LanguageSwitch() {
    const { locale, t } = useI18n();

    return (
        <div className="flex items-center gap-1 rounded-lg bg-slate-100 p-0.5" title={t('language.choose')}>
            <Languages className="ml-1 size-3.5 text-slate-400" />
            {LOCALES.map((option) => (
                <button
                    key={option.locale}
                    type="button"
                    aria-pressed={locale === option.locale}
                    onClick={() =>
                        router.put('/locale', { locale: option.locale }, { preserveState: true, preserveScroll: true })
                    }
                    className={`rounded-md px-1.5 py-0.5 text-[11px] font-semibold transition ${
                        locale === option.locale
                            ? 'bg-white text-blue-700 shadow-sm'
                            : 'text-slate-500 hover:text-slate-700'
                    }`}
                >
                    {option.label}
                </button>
            ))}
        </div>
    );
}

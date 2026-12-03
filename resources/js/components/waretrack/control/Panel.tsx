import type { ReactNode } from 'react';

import { useI18n } from '../../../lib/i18n';

/** A titled card of the control room. */
export function Panel({
    title,
    icon,
    aside,
    className = '',
    children,
}: {
    title: string;
    icon: ReactNode;
    aside?: ReactNode;
    className?: string;
    children: ReactNode;
}) {
    return (
        <section
            className={`flex min-h-0 flex-col rounded-2xl border border-slate-200/80 bg-white shadow-sm ${className}`}
        >
            <header className="flex items-center justify-between gap-3 border-b border-slate-100 px-4 py-3">
                <h2 className="flex items-center gap-2 text-sm font-bold text-slate-900 [&>svg]:size-4 [&>svg]:text-blue-600">
                    {icon}
                    {title}
                </h2>
                {aside}
            </header>
            <div className="min-h-0 flex-1 p-4">{children}</div>
        </section>
    );
}

/** A row of mutually exclusive choices. */
export function Segmented<T extends string | number>({
    value,
    options,
    onChange,
    label,
}: {
    value: T;
    options: { value: T; label: string }[];
    onChange: (value: T) => void;
    label: string;
}) {
    return (
        <div role="radiogroup" aria-label={label} className="flex gap-1 rounded-xl bg-slate-100 p-1">
            {options.map((option) => (
                <button
                    key={String(option.value)}
                    type="button"
                    role="radio"
                    aria-checked={value === option.value}
                    onClick={() => onChange(option.value)}
                    className={`flex-1 rounded-lg px-2 py-1 text-xs font-semibold transition ${
                        value === option.value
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

export function Toggle({
    checked,
    onChange,
    label,
}: {
    checked: boolean;
    onChange: (on: boolean) => void;
    label: string;
}) {
    return (
        <button
            type="button"
            role="switch"
            aria-checked={checked}
            aria-label={label}
            onClick={() => onChange(!checked)}
            className={`relative h-6 w-11 shrink-0 rounded-full transition ${checked ? 'bg-blue-600' : 'bg-slate-300'}`}
        >
            <span
                className={`absolute top-0.5 size-5 rounded-full bg-white shadow transition-all ${checked ? 'left-5.5' : 'left-0.5'}`}
            />
        </button>
    );
}

/** `error` may be a translation key, as the control room's validation messages are. */
export function FieldLabel({ label, error, children }: { label: string; error?: string; children: ReactNode }) {
    const { tx } = useI18n();
    return (
        <label className="block space-y-1">
            <span className="text-[11px] font-semibold text-slate-500">{label}</span>
            {children}
            {error && <span className="block text-[11px] font-medium text-red-600">{tx(error)}</span>}
        </label>
    );
}

export const inputClass =
    'w-full rounded-lg border border-slate-200 bg-white px-2.5 py-1.5 text-sm text-slate-800 outline-none focus:border-blue-400 focus:ring-2 focus:ring-blue-100';

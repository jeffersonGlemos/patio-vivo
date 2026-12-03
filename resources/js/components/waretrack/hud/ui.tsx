import type { ReactNode } from 'react';

import { useI18n } from '../../../lib/i18n';
import type { Tone } from '../../../lib/waretrack/yard';

export function Card({ className = '', children }: { className?: string; children: ReactNode }) {
    return (
        <div
            className={`pointer-events-auto rounded-2xl border border-white/80 bg-white/85 shadow-[0_12px_40px_-12px_rgba(15,23,42,0.22)] backdrop-blur-xl ${className}`}
        >
            {children}
        </div>
    );
}

const TONE: Record<Tone, string> = {
    slate: 'bg-slate-100 text-slate-600 ring-slate-500/15',
    blue: 'bg-blue-50 text-blue-700 ring-blue-600/20',
    amber: 'bg-amber-50 text-amber-700 ring-amber-600/20',
    emerald: 'bg-emerald-50 text-emerald-700 ring-emerald-600/20',
    indigo: 'bg-indigo-50 text-indigo-700 ring-indigo-600/20',
};

/** `label` may be a translation key. */
export function Badge({ label, tone }: { label: string; tone: Tone }) {
    const { tx } = useI18n();
    return (
        <span
            className={`inline-flex items-center rounded-full px-2 py-0.5 text-[11px] font-semibold whitespace-nowrap ring-1 ring-inset ${TONE[tone]}`}
        >
            {tx(label)}
        </span>
    );
}

export function ProgressBar({ value, tone = 'bg-blue-600' }: { value: number; tone?: string }) {
    return (
        <div className="h-1.5 w-full overflow-hidden rounded-full bg-slate-200/80">
            <div
                className={`h-full rounded-full transition-[width] duration-700 ease-out ${tone}`}
                style={{ width: `${Math.min(100, Math.max(0, value))}%` }}
            />
        </div>
    );
}

export function Field({ label, children }: { label: string; children: ReactNode }) {
    return (
        <div className="min-w-0">
            <dt className="text-[11px] font-medium text-slate-400">{label}</dt>
            <dd className="truncate text-sm font-semibold text-slate-800">{children}</dd>
        </div>
    );
}

export function IconButton({
    label,
    onClick,
    active = false,
    children,
}: {
    label: string;
    onClick: () => void;
    active?: boolean;
    children: ReactNode;
}) {
    return (
        <button
            type="button"
            title={label}
            aria-label={label}
            onClick={onClick}
            className={`flex size-9 items-center justify-center rounded-xl transition ${
                active ? 'bg-blue-600 text-white' : 'text-slate-500 hover:bg-slate-100 hover:text-blue-600'
            }`}
        >
            {children}
        </button>
    );
}

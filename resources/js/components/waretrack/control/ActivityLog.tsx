import { ClipboardList, Gauge, Megaphone, PackageOpen, Route, ScrollText, Truck } from 'lucide-react';
import { type ReactNode, useState } from 'react';

import { useActivityStore } from '../../../hooks/useActivityFeed';
import { useI18n } from '../../../lib/i18n';
import type { ActivityLine } from '../../../types/waretrack';
import { Panel } from './Panel';

type Filter = 'all' | ActivityLine['kind'];

const KINDS: { kind: ActivityLine['kind']; icon: ReactNode; tone: string }[] = [
    { kind: 'order', icon: <ClipboardList />, tone: 'bg-blue-50 text-blue-600' },
    { kind: 'receipt', icon: <PackageOpen />, tone: 'bg-emerald-50 text-emerald-600' },
    { kind: 'dock', icon: <Truck />, tone: 'bg-indigo-50 text-indigo-600' },
    { kind: 'mission', icon: <Route />, tone: 'bg-amber-50 text-amber-600' },
    { kind: 'notice', icon: <Megaphone />, tone: 'bg-rose-50 text-rose-600' },
    { kind: 'simulation', icon: <Gauge />, tone: 'bg-slate-100 text-slate-600' },
];

/** Everything that happened, newest first, as the server logs it; new lines arrive live. */
export function ActivityLog() {
    const { t, tx, time } = useI18n();
    const lines = useActivityStore((state) => state.lines);
    const [filter, setFilter] = useState<Filter>('all');
    const shown = filter === 'all' ? lines : lines.filter((line) => line.kind === filter);

    return (
        <Panel
            title={t('control.activity')}
            icon={<ScrollText />}
            className="h-full"
            aside={<span className="text-[11px] text-slate-400">{t('control.activity_live')}</span>}
        >
            <div className="flex h-full flex-col gap-3">
                <div className="flex flex-wrap gap-1">
                    {(['all', ...KINDS.map((entry) => entry.kind)] as Filter[]).map((kind) => (
                        <button
                            key={kind}
                            type="button"
                            aria-pressed={filter === kind}
                            onClick={() => setFilter(kind)}
                            className={`rounded-full px-2.5 py-1 text-[11px] font-semibold transition ${
                                filter === kind
                                    ? 'bg-slate-900 text-white'
                                    : 'bg-slate-100 text-slate-500 hover:text-slate-800'
                            }`}
                        >
                            {t(`control.activity_kind.${kind}`)}
                        </button>
                    ))}
                </div>
                <ol className="min-h-0 flex-1 space-y-1 overflow-y-auto pr-1">
                    {shown.length === 0 && (
                        <li className="py-6 text-center text-xs text-slate-400">{t('control.activity_empty')}</li>
                    )}
                    {shown.map((line) => {
                        const kind = KINDS.find((entry) => entry.kind === line.kind) ?? KINDS[KINDS.length - 1];
                        return (
                            <li
                                key={line.id}
                                className="flex items-start gap-2.5 rounded-lg px-1.5 py-1.5 hover:bg-slate-50"
                            >
                                <span
                                    className={`mt-0.5 flex size-6 shrink-0 items-center justify-center rounded-md [&>svg]:size-3.5 ${kind.tone}`}
                                >
                                    {kind.icon}
                                </span>
                                <span className="min-w-0 flex-1 text-xs leading-snug text-slate-700">
                                    {tx(line.message)}
                                </span>
                                <time className="shrink-0 text-[11px] text-slate-400 tabular-nums">
                                    {time(Date.parse(line.createdAt))}
                                </time>
                            </li>
                        );
                    })}
                </ol>
            </div>
        </Panel>
    );
}

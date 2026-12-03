import { Activity } from 'lucide-react';
import type { ReactNode } from 'react';

import { useDocks } from '../../../hooks/useDocks';
import { useWarehouseStore } from '../../../hooks/useWarehouseStore';
import { useI18n } from '../../../lib/i18n';
import { DOCK_PHASE, dockName, duration, liveOf, phaseBadge, statusOf, type Tone } from '../../../lib/waretrack/yard';
import type { ActorKind, OpsTab, Selection } from '../../../types/waretrack';
import { Badge, Card, ProgressBar } from './ui';

interface Row extends Selection {
    title: string;
    detail: string;
    badge: { label: string; tone: Tone };
    progress: number;
    progressLabel: ReactNode;
}

const TABS: { id: OpsTab; label: string }[] = [
    { id: 'docks', label: 'ops.docks' },
    { id: 'trucks', label: 'ops.trucks' },
    { id: 'forklifts', label: 'ops.forklifts' },
    { id: 'pickers', label: 'ops.pickers' },
];

const KIND_FOR: Record<Exclude<OpsTab, 'docks'>, ActorKind> = {
    trucks: 'truck',
    forklifts: 'forklift',
    pickers: 'picker',
};

export function OperationsPanel() {
    const actors = useWarehouseStore((state) => state.fleet.actors);
    const frame = useWarehouseStore((state) => state.frame);
    const tab = useWarehouseStore((state) => state.opsTab);
    const setTab = useWarehouseStore((state) => state.setOpsTab);
    const selection = useWarehouseStore((state) => state.selection);
    const select = useWarehouseStore((state) => state.select);
    const docks = useDocks();
    const i18n = useI18n();

    const actorRows = (kind: ActorKind): Row[] =>
        actors
            .filter((actor) => actor.kind === kind)
            .map((actor) => {
                const live = liveOf(frame, actor.code);
                const phase = live?.phase ?? 'arrived';

                return {
                    kind,
                    id: actor.code,
                    title: `${actor.code} · ${actor.name}`,
                    detail: statusOf(i18n, actor, live),
                    badge: phaseBadge(actor, live),
                    progress: (live?.progress ?? 0) * 100,
                    progressLabel: actor.mission && phase !== 'arrived' ? duration(live?.remainingS ?? 0) : '—',
                };
            });

    const rows: Record<OpsTab, Row[]> = {
        docks: docks.map((state) => ({
            kind: 'dock',
            id: state.dock.code,
            title: `${dockName(i18n, state.dock.code)} · ${state.dock.warehouse}`,
            detail: state.truck ? `${state.truck.code} · ${i18n.tx(state.label)}` : i18n.t('dock.no_truck'),
            badge: DOCK_PHASE[state.phase],
            progress: state.progress * 100,
            progressLabel: state.phase === 'free' ? '—' : duration(state.remainingS),
        })),
        trucks: actorRows(KIND_FOR.trucks),
        forklifts: actorRows(KIND_FOR.forklifts),
        pickers: actorRows(KIND_FOR.pickers),
    };

    return (
        <Card className="absolute right-4 bottom-4 w-[420px] p-4">
            <p className="flex items-center gap-2 text-sm font-bold text-slate-900">
                <Activity className="size-4 text-blue-600" />
                {i18n.t('ops.title')}
            </p>

            <div className="mt-3 grid grid-cols-4 gap-1 rounded-xl bg-slate-100 p-1">
                {TABS.map(({ id, label }) => (
                    <button
                        type="button"
                        key={id}
                        onClick={() => setTab(id)}
                        className={`truncate rounded-lg px-1 py-1.5 text-[11px] font-semibold transition ${
                            tab === id ? 'bg-white text-blue-700 shadow-sm' : 'text-slate-500 hover:text-slate-700'
                        }`}
                    >
                        {i18n.t(label)} <span className="text-slate-400">{rows[id].length}</span>
                    </button>
                ))}
            </div>

            <ul className="mt-3 max-h-[188px] space-y-1 overflow-y-auto pr-1">
                {rows[tab].map((row) => {
                    const active = selection?.kind === row.kind && selection.id === row.id;

                    return (
                        <li key={row.id}>
                            <button
                                type="button"
                                onClick={() => select({ kind: row.kind, id: row.id })}
                                className={`w-full rounded-xl px-3 py-2 text-left transition ${
                                    active ? 'bg-blue-50 ring-1 ring-blue-200' : 'hover:bg-slate-50'
                                }`}
                            >
                                <div className="flex items-center justify-between gap-3">
                                    <span className="min-w-0">
                                        <span className="block truncate text-sm font-semibold text-slate-800">
                                            {row.title}
                                        </span>
                                        <span className="block truncate text-xs text-slate-400">{row.detail}</span>
                                    </span>
                                    <Badge {...row.badge} />
                                </div>
                                <div className="mt-2 flex items-center gap-2">
                                    <ProgressBar value={row.progress} />
                                    <span className="w-20 shrink-0 text-right text-[11px] font-semibold text-slate-500 tabular-nums">
                                        {row.progressLabel}
                                    </span>
                                </div>
                            </button>
                        </li>
                    );
                })}
            </ul>
        </Card>
    );
}

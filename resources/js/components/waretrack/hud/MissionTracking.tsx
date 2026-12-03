import { Check, Route as RouteIcon } from 'lucide-react';

import { useWarehouseStore } from '../../../hooks/useWarehouseStore';
import { type Text, useI18n } from '../../../lib/i18n';
import { duration, liveOf, phaseBadge, statusOf } from '../../../lib/waretrack/yard';
import type { ActorPlan, ActorState } from '../../../types/waretrack';
import { Badge, Card, ProgressBar } from './ui';

const MAX_STEPS = 6;

/** The selected actor's mission as a timeline of its stops; a truck when nothing is selected. */
export function MissionTracking() {
    const actor = useWarehouseStore((state) => {
        const { selection, fleet } = state;
        // An order is followed through whoever is working on it now.
        const order = selection?.kind === 'order' ? fleet.orders.find((o) => o.code === selection.id) : undefined;
        // A delivery, through the truck at the dock, then the checker, then the forklift.
        const receipt = selection?.kind === 'receipt' ? fleet.receipts.find((r) => r.code === selection.id) : undefined;
        const worker =
            order?.status === 'picking'
                ? order.picker
                : order?.status === 'loading'
                  ? order.truck
                  : receipt?.status === 'unloading'
                    ? receipt.truck
                    : receipt?.status === 'checking'
                      ? receipt.checker
                      : receipt?.status === 'putaway'
                        ? receipt.forklift
                        : null;
        if (worker) return fleet.actors.find((a) => a.code === worker);
        const selected = fleet.actors.find((a) => a.code === selection?.id && a.kind === selection.kind);
        return selected ?? fleet.actors.find((a) => a.kind === 'truck' && a.mission);
    });
    const live = useWarehouseStore((state) => (actor ? liveOf(state.frame, actor.code) : undefined));
    const select = useWarehouseStore((state) => state.select);
    const i18n = useI18n();

    if (!actor?.mission) return null;
    const { mission } = actor;
    const stops = mission.route.stops;
    const current = live?.phase === 'arrived' ? stops.length : (live?.stop ?? 0);
    // Long missions (a picker's rounds) show a window of stops around the current one.
    const first = Math.max(0, Math.min(current - 2, stops.length - MAX_STEPS));
    const steps: { index: number; label: Text }[] = [
        ...stops
            .slice(first, first + MAX_STEPS - 1)
            .map((stop, offset) => ({ index: first + offset, label: stop.label })),
        { index: stops.length, label: 'mission.end' },
    ];

    return (
        <Card className="absolute bottom-4 left-4 w-[600px] p-4">
            <div className="flex items-start justify-between gap-4">
                <div className="min-w-0">
                    <p className="text-[11px] font-semibold tracking-wide text-slate-400 uppercase">
                        {i18n.t('mission.tracking')}
                    </p>
                    <h3 className="truncate text-base font-bold text-slate-900">{i18n.tx(mission.label)}</h3>
                </div>
                <div className="shrink-0 text-right">
                    <p className="font-mono text-xs font-semibold text-blue-600">{mission.code}</p>
                    <p className="text-xs text-slate-500">
                        {live?.phase === 'arrived'
                            ? i18n.t('mission.done')
                            : i18n.t('mission.ends_at', {
                                  time: i18n.time(Date.now() + (live?.remainingS ?? 0) * 1000),
                              })}
                    </p>
                </div>
            </div>

            <ol className="mt-4 grid" style={{ gridTemplateColumns: `repeat(${steps.length}, minmax(0, 1fr))` }}>
                {steps.map((step, position) => {
                    const done = step.index < current;
                    const now = step.index === current;

                    return (
                        <li key={step.index} className="relative flex flex-col items-center px-1 text-center">
                            {position < steps.length - 1 && (
                                <span
                                    className={`absolute top-3 left-1/2 h-0.5 w-full ${done ? 'bg-blue-600' : 'bg-slate-200'}`}
                                />
                            )}
                            <span
                                className={`relative z-10 flex size-6 items-center justify-center rounded-full ${
                                    done
                                        ? 'bg-blue-600 text-white'
                                        : now
                                          ? 'bg-white text-blue-600 ring-4 ring-blue-100 outline-2 outline-blue-600'
                                          : 'border-2 border-slate-200 bg-white'
                                }`}
                            >
                                {done && <Check className="size-3.5" strokeWidth={3} />}
                                {now && <span className="size-2 animate-pulse rounded-full bg-blue-600" />}
                            </span>
                            <span
                                className={`mt-2 line-clamp-2 text-[11px] leading-tight font-semibold ${done || now ? 'text-slate-800' : 'text-slate-400'}`}
                            >
                                {i18n.tx(step.label)}
                            </span>
                        </li>
                    );
                })}
            </ol>

            <ActorStrip actor={actor} live={live} onSelect={() => select({ kind: actor.kind, id: actor.code })} />
        </Card>
    );
}

function ActorStrip({
    actor,
    live,
    onSelect,
}: {
    actor: ActorPlan;
    live: ActorState | undefined;
    onSelect: () => void;
}) {
    const phase = phaseBadge(actor, live);
    const i18n = useI18n();

    return (
        <button
            type="button"
            onClick={onSelect}
            className="mt-4 flex w-full items-center gap-4 rounded-xl bg-slate-50 p-3 text-left transition hover:bg-blue-50"
        >
            <span className="flex size-10 shrink-0 items-center justify-center rounded-xl bg-white text-blue-600 shadow-sm">
                <RouteIcon className="size-5" />
            </span>
            <span className="min-w-0 flex-1">
                <span className="flex items-center gap-2">
                    <span className="truncate text-sm font-bold text-slate-900">
                        {actor.code} · {actor.name}
                    </span>
                    <Badge {...phase} />
                </span>
                <span className="block truncate text-xs text-slate-500">{statusOf(i18n, actor, live)}</span>
            </span>
            <span className="w-28 shrink-0">
                <span className="mb-1 block text-right text-xs font-semibold text-slate-700 tabular-nums">
                    {live?.phase === 'arrived' ? '100%' : duration(live?.remainingS ?? 0)}
                </span>
                <ProgressBar value={(live?.progress ?? 0) * 100} />
            </span>
        </button>
    );
}

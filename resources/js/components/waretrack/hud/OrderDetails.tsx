import { Check, CircleDashed } from 'lucide-react';

import { useWarehouseStore } from '../../../hooks/useWarehouseStore';
import { useI18n } from '../../../lib/i18n';
import { ORDER_FLOW, ORDER_STATUS, pickProgress, stepOf } from '../../../lib/waretrack/orders';
import type { OrderCard, SelectionKind } from '../../../types/waretrack';
import { Badge, Field, ProgressBar } from './ui';

export function OrderDetails({ order }: { order: OrderCard }) {
    const select = useWarehouseStore((state) => state.select);
    const { label, tone } = ORDER_STATUS[order.status];
    const { picked, total } = pickProgress(order);
    const step = stepOf(order.status);
    const { t, tx, number } = useI18n();

    const people: { kind: SelectionKind; id: string | null; role: string }[] = [
        { kind: 'picker', id: order.picker, role: 'kind.picker' },
        { kind: 'forklift', id: order.forklift, role: 'kind.forklift' },
        { kind: 'truck', id: order.truck, role: 'kind.truck' },
        { kind: 'dock', id: order.dock, role: 'kind.dock' },
    ];

    return (
        <>
            <div className="flex items-center justify-between">
                {order.awaitingRelease ? (
                    <Badge label="order.awaiting_release" tone="amber" />
                ) : (
                    <Badge label={label} tone={tone} />
                )}
                <span className="text-xs text-slate-500">
                    {order.customer} · {order.city}
                </span>
            </div>
            {order.note && <p className="rounded-xl bg-slate-50 p-3 text-xs text-slate-600">{tx(order.note)}</p>}

            {order.status !== 'cancelled' && (
                <ol className="space-y-1.5">
                    {ORDER_FLOW.map((flow, index) => {
                        const done = index < step || order.status === 'shipped';
                        const now = index === step && order.status !== 'shipped';
                        return (
                            <li key={flow} className="flex items-center gap-2 text-xs">
                                {done ? (
                                    <Check className="size-3.5 text-blue-600" />
                                ) : (
                                    <CircleDashed className={`size-3.5 ${now ? 'text-blue-500' : 'text-slate-300'}`} />
                                )}
                                <span
                                    className={
                                        now
                                            ? 'font-semibold text-slate-900'
                                            : done
                                              ? 'text-slate-600'
                                              : 'text-slate-400'
                                    }
                                >
                                    {t(ORDER_STATUS[flow].label)}
                                </span>
                            </li>
                        );
                    })}
                </ol>
            )}

            <div className="grid grid-cols-2 gap-1.5">
                {people.map((person) => (
                    <button
                        key={person.role}
                        type="button"
                        disabled={!person.id}
                        onClick={() => person.id && select({ kind: person.kind, id: person.id })}
                        className="rounded-lg bg-slate-50 px-2.5 py-1.5 text-left transition enabled:hover:bg-blue-50 disabled:opacity-50"
                    >
                        <p className="text-[10px] text-slate-400">{t(person.role)}</p>
                        <p className="font-mono text-xs font-semibold text-slate-800">{person.id ?? '—'}</p>
                    </button>
                ))}
            </div>

            {total > 0 && (
                <div className="space-y-1.5">
                    <div className="flex justify-between text-xs">
                        <span className="font-semibold text-slate-700">{t('order.picking')}</span>
                        <span className="text-slate-500">{t('order.units_of', { picked, total })}</span>
                    </div>
                    <ProgressBar
                        value={(picked / total) * 100}
                        tone={picked === total ? 'bg-emerald-500' : 'bg-amber-500'}
                    />
                    <ul className="space-y-0.5">
                        {order.tasks.map((task) => (
                            <li key={`${task.location}${task.sku}`}>
                                <button
                                    type="button"
                                    onClick={() => select({ kind: 'location', id: task.location })}
                                    className="flex w-full items-center justify-between rounded-md px-1.5 py-0.5 text-[11px] transition hover:bg-slate-50"
                                >
                                    <span className="flex items-center gap-1.5 font-mono text-slate-700">
                                        <span
                                            className={`size-1.5 rounded-full ${task.picked ? 'bg-emerald-500' : 'bg-amber-400'}`}
                                        />
                                        {task.location}
                                    </span>
                                    <span className="text-slate-500">
                                        {task.quantity}× {task.sku}
                                    </span>
                                </button>
                            </li>
                        ))}
                    </ul>
                </div>
            )}

            <div className="space-y-1">
                <p className="text-xs font-semibold text-slate-700">{t('order.items')}</p>
                {order.lines.map((line) => (
                    <div key={line.sku} className="flex justify-between gap-2 text-[11px]">
                        <span className="truncate text-slate-600">{line.name}</span>
                        <span className="shrink-0 font-mono text-slate-500">
                            {line.reserved < line.quantity
                                ? t('order.partial', { reserved: line.reserved, quantity: line.quantity })
                                : line.quantity}
                        </span>
                    </div>
                ))}
            </div>

            {order.boxes.length > 0 && (
                <dl className="grid grid-cols-3 gap-x-3 gap-y-2">
                    <Field label={t('order.volumes')}>{number(order.boxes.length)}</Field>
                    <Field label={t('order.weight')}>{number(order.weightKg, 2)} kg</Field>
                    <Field label={t('order.pallets')}>{order.pallets}</Field>
                    <Field label={t('order.cubage')}>{number(order.volumeM3, 2)} m³</Field>
                    <Field label={t('order.boxes')}>{summarizeBoxes(order, tx)}</Field>
                </dl>
            )}
        </>
    );
}

function summarizeBoxes(order: OrderCard, tx: (text: string) => string): string {
    const counts = new Map<string, number>();
    for (const box of order.boxes) counts.set(box.kind, (counts.get(box.kind) ?? 0) + 1);

    return [...counts].map(([kind, count]) => `${count}× ${tx(kind)}`).join(' · ');
}

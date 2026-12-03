import { router, usePage } from '@inertiajs/react';
import { Ban, Database, Pause, Play, Search, Unlock } from 'lucide-react';
import { type ReactNode, useMemo, useState } from 'react';

import { serverNow, useWarehouseStore } from '../../../hooks/useWarehouseStore';
import { type I18n, useI18n } from '../../../lib/i18n';
import { ORDER_FLOW, ORDER_STATUS, pickProgress, stepOf } from '../../../lib/waretrack/orders';
import { putawayProgress, RECEIPT_FLOW, RECEIPT_STATUS, receiptStep } from '../../../lib/waretrack/receipts';
import { isPaused, liveOf, phaseBadge, statusOf, type Tone, warehouseName } from '../../../lib/waretrack/yard';
import type { MissionSummary, OrderCard, ProductRow, ReceiptCard } from '../../../types/waretrack';
import { Badge } from '../hud/ui';
import { Panel } from './Panel';

type Tab = 'orders' | 'receipts' | 'missions' | 'products' | 'slots' | 'vehicles';

const TABS: Tab[] = ['orders', 'receipts', 'missions', 'products', 'slots', 'vehicles'];
const ACTION = { preserveScroll: true, preserveState: true } as const;

/** The records behind the yard, with the commands that act on a single one. */
export function RecordsPanel({ missions, products }: { missions: MissionSummary[]; products: ProductRow[] }) {
    const { t } = useI18n();
    const [tab, setTab] = useState<Tab>('orders');
    const [query, setQuery] = useState('');
    const errors = usePage().props.errors as Record<string, string> | undefined;
    const problem = errors?.mission ?? errors?.order;

    return (
        <Panel
            title={t('control.records')}
            icon={<Database />}
            className="h-full"
            aside={
                <label className="flex items-center gap-1.5 rounded-lg bg-slate-100 px-2 py-1">
                    <Search className="size-3.5 text-slate-400" />
                    <input
                        value={query}
                        onChange={(event) => setQuery(event.target.value)}
                        placeholder={t('control.filter')}
                        className="w-40 bg-transparent text-xs outline-none"
                    />
                </label>
            }
        >
            <div className="flex h-full flex-col gap-3">
                <div className="flex gap-1 border-b border-slate-100">
                    {TABS.map((id) => (
                        <button
                            key={id}
                            type="button"
                            aria-pressed={tab === id}
                            onClick={() => setTab(id)}
                            className={`-mb-px border-b-2 px-3 py-1.5 text-xs font-semibold transition ${
                                tab === id
                                    ? 'border-blue-600 text-blue-700'
                                    : 'border-transparent text-slate-500 hover:text-slate-800'
                            }`}
                        >
                            {t(`control.tab.${id}`)}
                        </button>
                    ))}
                </div>
                {problem && (
                    <p className="rounded-lg bg-red-50 px-3 py-2 text-xs font-medium text-red-700">{problem}</p>
                )}
                <div className="min-h-0 flex-1 overflow-auto">
                    {tab === 'orders' && <OrdersTable query={query} />}
                    {tab === 'receipts' && <ReceiptsTable query={query} />}
                    {tab === 'missions' && <MissionsTable missions={missions} query={query} />}
                    {tab === 'products' && <ProductsTable products={products} query={query} />}
                    {tab === 'slots' && <SlotsTable query={query} />}
                    {tab === 'vehicles' && <VehiclesTable query={query} />}
                </div>
            </div>
        </Panel>
    );
}

const matches = (query: string, ...values: (string | null | undefined)[]) =>
    query.trim() === '' || values.some((value) => value?.toLowerCase().includes(query.trim().toLowerCase()));

function Table({ head, children }: { head: string[]; children: ReactNode }) {
    return (
        <table className="w-full text-left text-xs">
            <thead className="sticky top-0 bg-white text-[11px] text-slate-400">
                <tr>
                    {head.map((label) => (
                        <th key={label} className="px-2 py-1.5 font-semibold whitespace-nowrap">
                            {label}
                        </th>
                    ))}
                </tr>
            </thead>
            <tbody className="divide-y divide-slate-100 text-slate-700">{children}</tbody>
        </table>
    );
}

const Cell = ({ children, mono = false }: { children: ReactNode; mono?: boolean }) => (
    <td className={`px-2 py-1.5 whitespace-nowrap ${mono ? 'font-mono text-[11px]' : ''}`}>{children}</td>
);

function ActionButton({
    onClick,
    icon,
    label,
    tone = 'slate',
}: {
    onClick: () => void;
    icon: ReactNode;
    label: string;
    tone?: 'slate' | 'red' | 'blue';
}) {
    const tones = {
        slate: 'text-slate-600 hover:bg-slate-100',
        red: 'text-red-600 hover:bg-red-50',
        blue: 'text-blue-700 hover:bg-blue-50',
    };
    return (
        <button
            type="button"
            onClick={onClick}
            className={`inline-flex items-center gap-1 rounded-md px-1.5 py-0.5 text-[11px] font-semibold transition [&>svg]:size-3.5 ${tones[tone]}`}
        >
            {icon}
            {label}
        </button>
    );
}

function OrdersTable({ query }: { query: string }) {
    const i18n = useI18n();
    const { t } = i18n;
    const orders = useWarehouseStore((state) => state.fleet.orders);
    const shown = orders.filter((order) => matches(query, order.code, order.customer, order.city, order.warehouse));

    return (
        <Table
            head={[
                t('kind.order'),
                t('control.col.customer'),
                t('kind.warehouse'),
                t('control.col.status'),
                t('control.col.progress'),
                t('control.col.team'),
                '',
            ]}
        >
            {shown.map((order) => (
                <tr key={order.code}>
                    <Cell mono>{order.code}</Cell>
                    <Cell>
                        {order.customer} · {order.city}
                    </Cell>
                    <Cell>{warehouseName(i18n, order.warehouse)}</Cell>
                    <Cell>
                        {order.awaitingRelease ? (
                            <Badge label="order.awaiting_release" tone="amber" />
                        ) : (
                            <Badge {...ORDER_STATUS[order.status]} />
                        )}
                    </Cell>
                    <Cell>
                        <Steps order={order} />
                    </Cell>
                    <td className="px-2 py-1.5">
                        <span className="flex max-w-56 flex-wrap gap-1 font-mono text-[10px]">
                            {[order.picker, order.forklift, order.truck, order.dock].filter(Boolean).map((code) => (
                                <span key={code} className="rounded bg-slate-100 px-1 py-px text-slate-600">
                                    {code}
                                </span>
                            ))}
                            {!order.picker && !order.truck && '—'}
                        </span>
                    </td>
                    <Cell>
                        {order.awaitingRelease && (
                            <ActionButton
                                tone="blue"
                                icon={<Unlock />}
                                label={t('control.release')}
                                onClick={() => router.post(`/waretrack/orders/${order.code}/release`, {}, ACTION)}
                            />
                        )}
                    </Cell>
                </tr>
            ))}
        </Table>
    );
}

function ReceiptsTable({ query }: { query: string }) {
    const i18n = useI18n();
    const { t, tx } = i18n;
    const receipts = useWarehouseStore((state) => state.fleet.receipts);
    const shown = receipts.filter((receipt) => matches(query, receipt.code, receipt.supplier, receipt.warehouse));

    return (
        <Table
            head={[
                t('kind.receipt'),
                t('control.col.supplier'),
                t('kind.warehouse'),
                t('control.col.status'),
                t('control.col.progress'),
                t('control.col.team'),
                t('control.col.note'),
            ]}
        >
            {shown.map((receipt) => (
                <tr key={receipt.code}>
                    <Cell mono>{receipt.code}</Cell>
                    <Cell>{receipt.supplier}</Cell>
                    <Cell>{warehouseName(i18n, receipt.warehouse)}</Cell>
                    <Cell>
                        <Badge {...RECEIPT_STATUS[receipt.status]} />
                    </Cell>
                    <Cell>
                        <ReceiptSteps receipt={receipt} />
                    </Cell>
                    <td className="px-2 py-1.5">
                        <span className="flex max-w-56 flex-wrap gap-1 font-mono text-[10px]">
                            {[receipt.truck, receipt.dock, receipt.checker, receipt.forklift]
                                .filter(Boolean)
                                .map((code) => (
                                    <span key={code} className="rounded bg-slate-100 px-1 py-px text-slate-600">
                                        {code}
                                    </span>
                                ))}
                            {!receipt.truck && '—'}
                        </span>
                    </td>
                    <Cell>{receipt.note ? tx(receipt.note) : '—'}</Cell>
                </tr>
            ))}
        </Table>
    );
}

function ReceiptSteps({ receipt }: { receipt: ReceiptCard }) {
    const { t } = useI18n();
    const step = receiptStep(receipt.status);
    const { stored, total } = putawayProgress(receipt);
    if (receipt.status === 'cancelled') return <span className="text-slate-400">—</span>;

    return (
        <span className="flex items-center gap-2" title={t('receipt.pallets_stored', { stored, total })}>
            <span className="flex gap-0.5">
                {RECEIPT_FLOW.map((status, index) => (
                    <span
                        key={status}
                        title={t(`receipt.step.${status}`)}
                        className={`h-1.5 w-4 rounded-full ${
                            index < step || receipt.status === 'stored'
                                ? 'bg-blue-600'
                                : index === step
                                  ? 'bg-blue-300'
                                  : 'bg-slate-200'
                        }`}
                    />
                ))}
            </span>
            <span className="text-[11px] text-slate-400 tabular-nums">
                {stored}/{total}
            </span>
        </span>
    );
}

function Steps({ order }: { order: OrderCard }) {
    const { t } = useI18n();
    const step = stepOf(order.status);
    const { picked, total } = pickProgress(order);
    if (order.status === 'cancelled') return <span className="text-slate-400">—</span>;

    return (
        <span className="flex items-center gap-2" title={t('orders.units_picked', { picked, total })}>
            <span className="flex gap-0.5">
                {ORDER_FLOW.map((status, index) => (
                    <span
                        key={status}
                        title={t(ORDER_STATUS[status].label)}
                        className={`h-1.5 w-4 rounded-full ${
                            index < step || order.status === 'shipped'
                                ? 'bg-blue-600'
                                : index === step
                                  ? 'bg-blue-300'
                                  : 'bg-slate-200'
                        }`}
                    />
                ))}
            </span>
            <span className="text-[11px] text-slate-400 tabular-nums">
                {picked}/{total}
            </span>
        </span>
    );
}

type MissionState = 'scheduled' | 'running' | 'paused' | 'done' | 'cancelled';

const MISSION_TONE: Record<MissionState, Tone> = {
    scheduled: 'indigo',
    running: 'blue',
    paused: 'amber',
    done: 'emerald',
    cancelled: 'slate',
};

function stateOf(mission: MissionSummary, now: number): MissionState {
    if (mission.cancelledAt) return 'cancelled';
    if (mission.pausedAt) return 'paused';
    if (Date.parse(mission.startedAt) > now) return 'scheduled';
    return Date.parse(mission.endsAt) <= now ? 'done' : 'running';
}

function MissionsTable({ missions, query }: { missions: MissionSummary[]; query: string }) {
    const { t, tx, time } = useI18n();
    // Re-read the clock with every frame, so states turn over without a reload.
    useWarehouseStore((state) => state.frame?.serverTime);
    const now = serverNow();
    const shown = missions.filter((mission) =>
        matches(query, mission.code, mission.actor, mission.order, tx(mission.label)),
    );

    return (
        <Table
            head={[
                t('control.col.mission'),
                t('control.actor'),
                t('control.col.what'),
                t('kind.order'),
                t('control.col.status'),
                t('control.col.window'),
                '',
            ]}
        >
            {shown.map((mission) => {
                const state = stateOf(mission, now);
                const path = `/waretrack/missions/${mission.code}`;
                return (
                    <tr key={mission.code}>
                        <Cell mono>{mission.code}</Cell>
                        <Cell mono>{mission.actor}</Cell>
                        <td className="max-w-64 truncate px-2 py-1.5">{tx(mission.label)}</td>
                        <Cell mono>{mission.order ?? '—'}</Cell>
                        <Cell>
                            <Badge label={`control.mission_state.${state}`} tone={MISSION_TONE[state]} />
                        </Cell>
                        <Cell>
                            <span className="tabular-nums">
                                {time(Date.parse(mission.startedAt))}–{time(Date.parse(mission.endsAt))}
                            </span>
                        </Cell>
                        <Cell>
                            {(state === 'running' || state === 'scheduled') && (
                                <ActionButton
                                    icon={<Pause />}
                                    label={t('control.pause')}
                                    onClick={() => router.post(`${path}/pause`, {}, ACTION)}
                                />
                            )}
                            {state === 'paused' && (
                                <ActionButton
                                    tone="blue"
                                    icon={<Play />}
                                    label={t('control.resume')}
                                    onClick={() => router.delete(`${path}/pause`, ACTION)}
                                />
                            )}
                            {(state === 'running' || state === 'scheduled') && !mission.order && (
                                <ActionButton
                                    tone="red"
                                    icon={<Ban />}
                                    label={t('control.cancel')}
                                    onClick={() => router.post(`${path}/cancellation`, {}, ACTION)}
                                />
                            )}
                        </Cell>
                    </tr>
                );
            })}
        </Table>
    );
}

function ProductsTable({ products, query }: { products: ProductRow[]; query: string }) {
    const { t, tx, number } = useI18n();
    const shown = products.filter((product) => matches(query, product.sku, product.name, product.category));

    return (
        <Table
            head={[
                'SKU',
                t('search.product'),
                t('control.col.category'),
                t('control.col.storage'),
                t('control.col.unit'),
                t('control.col.stock'),
                t('control.col.reserved'),
                t('warehouse.slots'),
            ]}
        >
            {shown.map((product) => (
                <tr key={product.sku}>
                    <Cell mono>{product.sku}</Cell>
                    <Cell>{product.name}</Cell>
                    <Cell>{tx(`category.${product.category}`).replace(/^category\./, '')}</Cell>
                    <Cell>{t(`control.storage.${product.storage}`)}</Cell>
                    <Cell>
                        {number(product.volumeL, 1)} L · {number(product.weightKg, 2)} kg
                    </Cell>
                    <Cell>
                        <span className="font-semibold tabular-nums">{number(product.quantity)}</span>
                    </Cell>
                    <Cell>{number(product.reserved)}</Cell>
                    <Cell>{number(product.slots)}</Cell>
                </tr>
            ))}
        </Table>
    );
}

const SLOT_LIMIT = 150;

function SlotsTable({ query }: { query: string }) {
    const i18n = useI18n();
    const { t, number } = i18n;
    const locations = useWarehouseStore((state) => state.locations);
    const all = useMemo(
        () =>
            locations.filter((slot) =>
                matches(query, slot.code, ...slot.lines.flatMap((line) => [line.sku, line.name])),
            ),
        [locations, query],
    );
    const shown = all.slice(0, SLOT_LIMIT);

    return (
        <>
            <Table
                head={[
                    t('kind.location'),
                    t('kind.warehouse'),
                    t('control.col.kind'),
                    t('slot.volume_used'),
                    t('control.col.contents'),
                    t('kpi.units'),
                ]}
            >
                {shown.map((slot) => {
                    const fill = (slot.usedM3 / slot.capacityM3) * 100;
                    return (
                        <tr key={slot.code}>
                            <Cell mono>{slot.code}</Cell>
                            <Cell>{warehouseName(i18n, slot.warehouse)}</Cell>
                            <Cell>{t(slot.kind === 'picking' ? 'slot.kind.picking' : 'slot.kind.reserve')}</Cell>
                            <Cell>
                                <span className="flex items-center gap-2">
                                    <span className="h-1.5 w-16 overflow-hidden rounded-full bg-blue-100">
                                        <span
                                            className={`block h-full rounded-full ${fill > 90 ? 'bg-amber-500' : 'bg-blue-600'}`}
                                            style={{ width: `${Math.min(100, fill)}%` }}
                                        />
                                    </span>
                                    <span className="tabular-nums">{number(fill)}%</span>
                                </span>
                            </Cell>
                            <td className="max-w-64 truncate px-2 py-1.5">
                                {slot.lines.map((line) => line.name).join(', ') || t('slot.empty')}
                            </td>
                            <Cell>{number(slot.lines.reduce((sum, line) => sum + line.quantity, 0))}</Cell>
                        </tr>
                    );
                })}
            </Table>
            {all.length > SLOT_LIMIT && (
                <p className="py-2 text-center text-[11px] text-slate-400">
                    {t('control.more_rows', { shown: SLOT_LIMIT, total: all.length })}
                </p>
            )}
        </>
    );
}

function VehiclesTable({ query }: { query: string }) {
    const i18n: I18n = useI18n();
    const { t, number } = i18n;
    const actors = useWarehouseStore((state) => state.fleet.actors);
    const frame = useWarehouseStore((state) => state.frame);
    const shown = actors.filter((actor) => matches(query, actor.code, actor.name, actor.detail));

    return (
        <Table
            head={[
                t('control.col.code'),
                t('control.col.kind'),
                t('control.col.name'),
                t('control.col.detail'),
                t('actor.speed'),
                t('control.col.status'),
                t('control.col.mission'),
            ]}
        >
            {shown.map((actor) => {
                const live = liveOf(frame, actor.code);
                const phase = phaseBadge(actor, live);
                const status = statusOf(i18n, actor, live);
                return (
                    <tr key={actor.code}>
                        <Cell mono>{actor.code}</Cell>
                        <Cell>{t(`kind.${actor.kind}`)}</Cell>
                        <Cell>{actor.name}</Cell>
                        <Cell mono>{actor.detail ?? '—'}</Cell>
                        <Cell>{number(actor.maxSpeedMps * 3.6)} km/h</Cell>
                        <td className="max-w-72 truncate px-2 py-1.5">
                            <span className="mr-2 inline-block align-middle">
                                <Badge {...phase} />
                            </span>
                            {status !== t(phase.label) && status}
                        </td>
                        <Cell mono>
                            {(live?.phase !== 'arrived' || isPaused(actor)) && live?.mission ? live.mission : '—'}
                        </Cell>
                    </tr>
                );
            })}
        </Table>
    );
}

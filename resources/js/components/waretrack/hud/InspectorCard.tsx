import {
    PackageOpen,
    Building2,
    ClipboardList,
    Container,
    Forklift as ForkliftIcon,
    LayoutGrid,
    PersonStanding,
    Truck as TruckIcon,
    X,
} from 'lucide-react';
import type { ReactNode } from 'react';

import { useWarehouseStore } from '../../../hooks/useWarehouseStore';
import { useDocks } from '../../../hooks/useDocks';
import { type I18n, useI18n } from '../../../lib/i18n';
import {
    DOCK_PHASE,
    dockName,
    duration,
    phaseBadge,
    statusOf,
    stockOf,
    WAREHOUSE_KIND,
    warehouseName,
    type DockState,
} from '../../../lib/waretrack/yard';
import type {
    ActorPlan,
    ActorState,
    OrderCard,
    ReceiptCard,
    Site,
    SiteWarehouse,
    StorageSlot,
} from '../../../types/waretrack';
import { CATEGORY_COLORS } from '../scene/layout';
import { OrderDetails } from './OrderDetails';
import { ReceiptDetails } from './ReceiptDetails';
import { Badge, Card, Field, ProgressBar } from './ui';

export function InspectorCard() {
    const selection = useWarehouseStore((state) => state.selection);
    const site = useWarehouseStore((state) => state.site);
    const docks = useDocks();
    const locations = useWarehouseStore((state) => state.locations);
    const actors = useWarehouseStore((state) => state.fleet.actors);
    const orders = useWarehouseStore((state) => state.fleet.orders);
    const receipts = useWarehouseStore((state) => state.fleet.receipts);
    const frame = useWarehouseStore((state) => state.frame);
    const select = useWarehouseStore((state) => state.select);
    const i18n = useI18n();

    const body = selection
        ? inspect(i18n, site, locations, selection.kind, selection.id, {
              actor: actors.find((a) => a.code === selection.id),
              live: frame?.actors.find((a) => a.code === selection.id),
              docks,
              orders,
              receipts,
          })
        : null;
    if (!body) return null;

    return (
        <Card className="absolute top-[88px] right-[76px] max-h-[calc(100vh-440px)] min-h-0 w-80 overflow-y-auto">
            <div className="flex items-start justify-between gap-3 border-b border-slate-100 p-4">
                <div className="flex min-w-0 items-center gap-3">
                    <span className="flex size-9 shrink-0 items-center justify-center rounded-xl bg-blue-600 text-white [&>svg]:size-4.5">
                        {body.icon}
                    </span>
                    <div className="min-w-0">
                        <p className="text-[11px] font-semibold tracking-wide text-blue-600 uppercase">{body.kind}</p>
                        <h3 className="truncate text-base font-bold text-slate-900">{body.title}</h3>
                    </div>
                </div>
                <button
                    type="button"
                    aria-label={i18n.t('inspector.close')}
                    onClick={() => select(null)}
                    className="rounded-lg p-1 text-slate-400 transition hover:bg-slate-100 hover:text-slate-700"
                >
                    <X className="size-4" />
                </button>
            </div>
            <div className="space-y-4 p-4">{body.content}</div>
        </Card>
    );
}

interface Inspection {
    kind: string;
    title: string;
    icon: ReactNode;
    content: ReactNode;
}

interface FleetView {
    actor: ActorPlan | undefined;
    live: ActorState | undefined;
    docks: DockState[];
    orders: OrderCard[];
    receipts: ReceiptCard[];
}

const ACTOR: Record<ActorPlan['kind'], { label: string; icon: ReactNode }> = {
    truck: { label: 'kind.truck', icon: <TruckIcon /> },
    forklift: { label: 'kind.forklift', icon: <ForkliftIcon /> },
    picker: { label: 'kind.picker', icon: <PersonStanding /> },
};

function inspect(
    i18n: I18n,
    site: Site,
    locations: StorageSlot[],
    kind: string,
    id: string,
    fleet: FleetView,
): Inspection | null {
    const { t } = i18n;
    const nameOf = (code: string) =>
        warehouseName(i18n, code, site.warehouses.find((warehouse) => warehouse.code === code)?.name);

    switch (kind) {
        case 'truck':
        case 'forklift':
        case 'picker': {
            const { actor, live } = fleet;
            return actor
                ? {
                      kind: t(ACTOR[actor.kind].label),
                      title: `${actor.code} · ${actor.name}`,
                      icon: ACTOR[actor.kind].icon,
                      content: <ActorDetails actor={actor} live={live} />,
                  }
                : null;
        }
        case 'dock': {
            const state = fleet.docks.find((d) => d.dock.code === id);
            return state
                ? {
                      kind: t('kind.dock'),
                      title: `${dockName(i18n, state.dock.code)} · ${nameOf(state.dock.warehouse)}`,
                      icon: <Container />,
                      content: <DockDetails state={state} />,
                  }
                : null;
        }
        case 'warehouse': {
            const warehouse = site.warehouses.find((w) => w.code === id);
            return warehouse
                ? {
                      kind: t('kind.warehouse'),
                      title: nameOf(warehouse.code),
                      icon: <Building2 />,
                      content: (
                          <WarehouseDetails
                              warehouse={warehouse}
                              docks={fleet.docks.filter((d) => d.dock.warehouse === warehouse.code)}
                              slots={locations.filter((slot) => slot.warehouse === warehouse.code)}
                          />
                      ),
                  }
                : null;
        }
        case 'location': {
            const slot = locations.find((s) => s.code === id);
            return slot
                ? {
                      kind: t('kind.location'),
                      title: slot.code,
                      icon: <LayoutGrid />,
                      content: <SlotDetails slot={slot} warehouse={nameOf(slot.warehouse)} />,
                  }
                : null;
        }
        case 'order': {
            const order = fleet.orders.find((o) => o.code === id);
            return order
                ? {
                      kind: `${t('kind.order')} · ${nameOf(order.warehouse)}`,
                      title: order.code,
                      icon: <ClipboardList />,
                      content: <OrderDetails order={order} />,
                  }
                : null;
        }
        case 'receipt': {
            const receipt = fleet.receipts.find((r) => r.code === id);
            return receipt
                ? {
                      kind: `${t('kind.receipt')} · ${nameOf(receipt.warehouse)}`,
                      title: receipt.code,
                      icon: <PackageOpen />,
                      content: <ReceiptDetails receipt={receipt} />,
                  }
                : null;
        }
        default:
            return null;
    }
}

function DockDetails({ state }: { state: DockState }) {
    const select = useWarehouseStore((store) => store.select);
    const { label, tone } = DOCK_PHASE[state.phase];
    const { t, tx } = useI18n();

    return (
        <>
            <div className="flex items-center justify-between">
                <Badge label={label} tone={tone} />
                {state.phase !== 'free' && (
                    <span className="text-xs text-slate-500">
                        {t(state.phase === 'occupied' ? 'dock.frees_in' : 'dock.arrives_in', {
                            time: duration(state.remainingS),
                        })}
                    </span>
                )}
            </div>
            {state.truck ? (
                <button
                    type="button"
                    onClick={() => state.truck && select({ kind: 'truck', id: state.truck.code })}
                    className="w-full rounded-xl bg-slate-50 p-3 text-left transition hover:bg-blue-50"
                >
                    <p className="text-sm font-bold text-slate-900">
                        {state.truck.code} · {state.truck.name}
                    </p>
                    <p className="text-xs text-slate-500">{tx(state.label)}</p>
                    {state.truck.detail && <p className="font-mono text-[11px] text-slate-400">{state.truck.detail}</p>}
                </button>
            ) : (
                <p className="rounded-xl bg-slate-50 p-3 text-sm text-slate-500">{t('dock.none')}</p>
            )}
            {state.work && (
                <button
                    type="button"
                    onClick={() => state.work && select({ kind: 'forklift', id: state.work.forklift })}
                    className="flex w-full items-center justify-between rounded-xl bg-amber-50 px-3 py-2 text-left text-xs transition hover:bg-amber-100"
                >
                    <span className="font-semibold text-amber-900">
                        {t(state.work.operation === 'loading' ? 'dock.pallets_loaded' : 'dock.pallets_unloaded')}
                    </span>
                    <span className="font-mono text-amber-900">
                        {state.work.done}/{state.work.total} · {state.work.forklift}
                    </span>
                </button>
            )}
            {state.phase === 'occupied' && <Progress label={t('dock.time')} value={state.progress * 100} />}
        </>
    );
}

function WarehouseDetails({
    warehouse,
    docks,
    slots,
}: {
    warehouse: SiteWarehouse;
    docks: DockState[];
    slots: StorageSlot[];
}) {
    const stock = stockOf(slots);
    const i18n = useI18n();
    const { t, number } = i18n;

    return (
        <>
            <dl className="grid grid-cols-2 gap-x-4 gap-y-3">
                <Field label={t('warehouse.type')}>{t(WAREHOUSE_KIND[warehouse.kind])}</Field>
                {warehouse.tempMinC !== null && warehouse.tempMaxC !== null ? (
                    <Field label={t('warehouse.temperature')}>
                        {t('warehouse.temperature_range', { min: warehouse.tempMinC, max: warehouse.tempMaxC })}
                    </Field>
                ) : (
                    <Field label={t('ops.docks')}>{docks.length || '—'}</Field>
                )}
            </dl>
            <dl className="grid grid-cols-3 gap-x-4 gap-y-3 rounded-xl bg-slate-50 p-3">
                <Field label={t('warehouse.slots')}>{number(stock.slots)}</Field>
                <Field label={t('warehouse.occupied')}>{number(stock.occupied)}</Field>
                <Field label="SKUs">{number(stock.skus)}</Field>
            </dl>
            <Progress
                label={t('warehouse.volume_occupancy')}
                value={stock.capacityM3 > 0 ? (stock.usedM3 / stock.capacityM3) * 100 : 0}
            />
            <p className="text-xs text-slate-500">
                {t('warehouse.volume_in_use', { used: number(stock.usedM3), capacity: number(stock.capacityM3) })}
            </p>
            {docks.length > 0 && (
                <ul className="space-y-1.5">
                    {docks.map((state) => (
                        <li key={state.dock.code} className="flex items-center justify-between text-sm">
                            <span className="font-medium text-slate-700">
                                {dockName(i18n, state.dock.code)}
                                {state.truck && (
                                    <span className="ml-1.5 text-xs text-slate-400">{state.truck.code}</span>
                                )}
                            </span>
                            <Badge {...DOCK_PHASE[state.phase]} />
                        </li>
                    ))}
                </ul>
            )}
        </>
    );
}

function ActorDetails({ actor, live }: { actor: ActorPlan; live: ActorState | undefined }) {
    const mission = actor.mission;
    const upcoming =
        mission && live ? mission.route.stops.slice(live.stop ?? mission.route.stops.length).slice(0, 4) : [];
    const finished = !live || live.phase === 'arrived';
    const i18n = useI18n();
    const { t, tx, number } = i18n;

    return (
        <>
            <div className="flex items-center justify-between gap-3">
                <Badge {...phaseBadge(actor, live)} />
                {actor.detail && <span className="truncate text-xs text-slate-500">{actor.detail}</span>}
            </div>
            {mission ? (
                <>
                    <div className="rounded-xl bg-slate-50 p-3">
                        <p className="text-sm font-bold text-slate-900">{statusOf(i18n, actor, live)}</p>
                        <p className="text-xs text-slate-500">{tx(mission.label)}</p>
                        <p className="font-mono text-[11px] text-slate-400">
                            {mission.code} · {t('actor.travelled', { metres: number(live?.distance ?? 0) })}
                        </p>
                    </div>
                    <dl className="grid grid-cols-2 gap-x-4 gap-y-3">
                        <Field label={t('actor.speed')}>{number(mission.speedMps * 3.6)} km/h</Field>
                        <Field label={t(finished ? 'mission.done' : 'actor.expected_end')}>
                            {finished ? '—' : i18n.time(Date.now() + (live?.remainingS ?? 0) * 1000)}
                        </Field>
                        {!finished && <Field label={t('actor.remaining')}>{duration(live?.remainingS ?? 0)}</Field>}
                        <Field label={t('actor.stops')}>{mission.route.stops.length}</Field>
                    </dl>
                    <Progress label={t('actor.progress')} value={(live?.progress ?? 0) * 100} />
                    {upcoming.length > 0 && (
                        <div>
                            <p className="mb-1.5 text-[11px] font-medium text-slate-400">{t('actor.next_stops')}</p>
                            <ol className="space-y-1">
                                {upcoming.map((stop, index) => (
                                    <li key={`${stop.distance}${index}`} className="flex justify-between text-xs">
                                        <span
                                            className={index === 0 ? 'font-semibold text-slate-800' : 'text-slate-500'}
                                        >
                                            {tx(stop.label)}
                                        </span>
                                        <span className="text-slate-400 tabular-nums">{Math.round(stop.dwellS)} s</span>
                                    </li>
                                ))}
                            </ol>
                        </div>
                    )}
                </>
            ) : (
                <p className="rounded-xl bg-slate-50 p-3 text-sm text-slate-500">{t('actor.no_mission')}</p>
            )}
        </>
    );
}

function Progress({ label, value, tone }: { label: string; value: number; tone?: string }) {
    return (
        <div>
            <div className="mb-1.5 flex justify-between text-xs">
                <span className="font-medium text-slate-500">{label}</span>
                <span className="font-semibold text-slate-800 tabular-nums">{value.toFixed(0)}%</span>
            </div>
            <ProgressBar value={value} tone={tone} />
        </div>
    );
}

const SIDE: Record<string, string> = { E: 'slot.side.left', D: 'slot.side.right' };

function SlotDetails({ slot, warehouse }: { slot: StorageSlot; warehouse: string }) {
    const fill = (slot.usedM3 / slot.capacityM3) * 100;
    const units = slot.lines.reduce((sum, line) => sum + line.quantity, 0);
    const { t, tx, number, tag } = useI18n();
    const date = (iso: string) => new Intl.DateTimeFormat(tag, { timeZone: 'UTC' }).format(new Date(iso));

    return (
        <>
            <div className="flex items-center justify-between">
                <span className="rounded-full bg-slate-100 px-2 py-0.5 text-[11px] font-semibold text-slate-600">
                    {t(slot.kind === 'picking' ? 'slot.kind.picking' : 'slot.kind.reserve')}
                </span>
                <span className="text-xs text-slate-500">{warehouse}</span>
            </div>
            <dl className="grid grid-cols-4 gap-x-3 gap-y-3">
                <Field label={t('slot.aisle')}>{String(slot.aisle).padStart(2, '0')}</Field>
                <Field label={t('slot.side')}>{SIDE[slot.side] ? t(SIDE[slot.side]) : slot.side}</Field>
                <Field label={t('slot.bay')}>{String(slot.bay).padStart(2, '0')}</Field>
                <Field label={t('slot.level')}>{slot.level}</Field>
            </dl>
            <Progress label={t('slot.volume_used')} value={fill} tone={fill > 90 ? 'bg-amber-500' : undefined} />
            <dl className="grid grid-cols-2 gap-x-4 gap-y-3">
                <Field label={t('slot.free')}>{number(slot.capacityM3 - slot.usedM3, 2)} m³</Field>
                <Field label={t('order.weight')}>
                    {number(slot.weightKg)} / {number(slot.maxWeightKg)} kg
                </Field>
            </dl>
            {slot.lines.length === 0 ? (
                <p className="rounded-xl bg-slate-50 p-3 text-sm text-slate-500">{t('slot.empty_hint')}</p>
            ) : (
                <ul className="space-y-2">
                    {slot.lines.map((line) => (
                        <li key={`${line.sku}${line.lot}`} className="rounded-xl bg-slate-50 p-3">
                            <div className="flex items-start gap-2">
                                <span
                                    className="mt-1 size-2.5 shrink-0 rounded-sm"
                                    style={{ backgroundColor: CATEGORY_COLORS[line.category] ?? '#d6b98c' }}
                                />
                                <div className="min-w-0 flex-1">
                                    <p className="text-sm font-bold text-slate-900">{line.name}</p>
                                    <p className="font-mono text-[11px] text-slate-400">
                                        {line.sku} · {line.lot}
                                    </p>
                                </div>
                                <span className="text-sm font-bold text-slate-900 tabular-nums">
                                    {number(line.quantity)}
                                </span>
                            </div>
                            <div className="mt-1.5 flex justify-between pl-4.5 text-[11px] text-slate-500">
                                <span>{tx(`category.${line.category}`).replace(/^category\./, '')}</span>
                                <span>
                                    {line.reserved > 0 && `${t('slot.reserved', { count: line.reserved })} · `}
                                    {line.expiresOn
                                        ? t('slot.expires', { date: date(line.expiresOn) })
                                        : t('slot.no_expiry')}
                                </span>
                            </div>
                        </li>
                    ))}
                </ul>
            )}
            {units > 0 && (
                <p className="text-right text-xs text-slate-400">{t('slot.total_units', { count: number(units) })}</p>
            )}
        </>
    );
}

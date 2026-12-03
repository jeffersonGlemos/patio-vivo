import { router } from '@inertiajs/react';
import { ClipboardList, LoaderCircle, PackageOpen, Plus } from 'lucide-react';
import { useEffect, useRef, useState } from 'react';

import { useWarehouseStore } from '../../../hooks/useWarehouseStore';
import { useI18n } from '../../../lib/i18n';
import { warehouseName } from '../../../lib/waretrack/yard';
import { generateOrder, isOpen, ORDER_FLOW, ORDER_STATUS, pickProgress, stepOf } from '../../../lib/waretrack/orders';
import { announceReceipt, isReceiving } from '../../../lib/waretrack/receipts';
import type { OrderCard, OrderStatus, ReceiptCard } from '../../../types/waretrack';
import { ReceiptRow } from './ReceiptRow';
import { Badge, Card } from './ui';

const AWAITING = { label: 'order.awaiting_release', tone: 'amber' } as const;

const WAREHOUSES = [
    { code: 'WH-A', label: 'A' },
    { code: 'WH-B', label: 'B' },
    { code: 'WH-C', label: 'C' },
];

type Flow = 'orders' | 'receipts';

/** Goods going out and coming in, one tab each, sharing the warehouse picker and the action. */
export function OrdersPanel() {
    const orders = useWarehouseStore((state) => state.fleet.orders);
    const receipts = useWarehouseStore((state) => state.fleet.receipts);
    const [flow, setFlow] = useState<Flow>('orders');
    const selection = useWarehouseStore((state) => state.selection);
    const select = useWarehouseStore((state) => state.select);
    const [warehouse, setWarehouse] = useState('WH-A');
    const [busy, setBusy] = useState(false);
    const [error, setError] = useState<string | null>(null);
    const i18n = useI18n();

    // Picking an order or a delivery anywhere (search, the scene) opens its tab.
    const selected = selection?.kind;
    useEffect(() => {
        if (selected === 'order') setFlow('orders');
        if (selected === 'receipt') setFlow('receipts');
    }, [selected]);

    useStockReload(orders);
    useReceiptReload(receipts);

    const create = async () => {
        setBusy(true);
        setError(null);
        try {
            select(
                flow === 'orders'
                    ? {
                          kind: 'order',
                          id: await generateOrder(warehouse, (status) => i18n.t('order.generate_failed', { status })),
                      }
                    : {
                          kind: 'receipt',
                          id: await announceReceipt(warehouse, (status) =>
                              i18n.t('receipt.announce_failed', { status }),
                          ),
                      },
            );
        } catch (failure) {
            setError(failure instanceof Error ? failure.message : String(failure));
        } finally {
            setBusy(false);
        }
    };

    const open = flow === 'orders' ? orders.filter(isOpen).length : receipts.filter(isReceiving).length;

    return (
        <Card className="absolute top-[220px] bottom-[300px] left-4 flex w-[360px] min-h-[180px] flex-col p-4">
            <div className="flex items-center justify-between gap-2">
                <div className="flex rounded-lg bg-slate-100 p-0.5">
                    {(['orders', 'receipts'] as const).map((option) => (
                        <button
                            key={option}
                            type="button"
                            onClick={() => setFlow(option)}
                            className={`flex items-center gap-1.5 rounded-md px-2 py-1 text-xs font-bold whitespace-nowrap transition ${
                                flow === option ? 'bg-white text-slate-900 shadow-sm' : 'text-slate-500'
                            }`}
                        >
                            {option === 'orders' ? (
                                <ClipboardList className="size-3.5 text-blue-600" />
                            ) : (
                                <PackageOpen className="size-3.5 text-blue-600" />
                            )}
                            {i18n.t(option === 'orders' ? 'orders.title' : 'receipts.title')}
                        </button>
                    ))}
                </div>
                <div className="flex items-center gap-1.5">
                    <div className="flex rounded-lg bg-slate-100 p-0.5">
                        {WAREHOUSES.map((option) => (
                            <button
                                key={option.code}
                                type="button"
                                title={i18n.t(flow === 'orders' ? 'orders.from_warehouse' : 'receipts.to_warehouse', {
                                    warehouse: warehouseName(i18n, option.code),
                                })}
                                onClick={() => setWarehouse(option.code)}
                                className={`rounded-md px-2 py-0.5 text-[11px] font-semibold transition ${
                                    warehouse === option.code ? 'bg-white text-blue-700 shadow-sm' : 'text-slate-500'
                                }`}
                            >
                                {option.label}
                            </button>
                        ))}
                    </div>
                    <button
                        type="button"
                        onClick={create}
                        disabled={busy}
                        className="flex items-center gap-1 rounded-lg bg-blue-600 px-2.5 py-1 text-xs font-semibold whitespace-nowrap text-white transition hover:bg-blue-700 disabled:opacity-60"
                    >
                        {busy ? <LoaderCircle className="size-3.5 animate-spin" /> : <Plus className="size-3.5" />}
                        {i18n.t(flow === 'orders' ? 'orders.generate' : 'receipts.announce')}
                    </button>
                </div>
            </div>
            <p className="mt-1.5 text-[11px] text-slate-400">
                {i18n.t(flow === 'orders' ? 'orders.open' : 'receipts.open', { count: open })}
            </p>
            {error && <p className="mt-2 text-xs text-red-600">{error}</p>}

            <div className="-mx-2 mt-3 min-h-0 flex-1 space-y-1 overflow-y-auto px-2">
                {flow === 'receipts' ? (
                    receipts.length === 0 ? (
                        <p className="rounded-xl bg-slate-50 p-3 text-xs text-slate-500">{i18n.t('receipts.empty')}</p>
                    ) : (
                        receipts.map((receipt) => (
                            <ReceiptRow
                                key={receipt.code}
                                receipt={receipt}
                                selected={selection?.kind === 'receipt' && selection.id === receipt.code}
                                onSelect={() => select({ kind: 'receipt', id: receipt.code })}
                            />
                        ))
                    )
                ) : orders.length === 0 ? (
                    <p className="rounded-xl bg-slate-50 p-3 text-xs text-slate-500">{i18n.t('orders.empty')}</p>
                ) : (
                    orders.map((order) => (
                        <OrderRow
                            key={order.code}
                            order={order}
                            selected={selection?.kind === 'order' && selection.id === order.code}
                            onSelect={() => select({ kind: 'order', id: order.code })}
                        />
                    ))
                )}
            </div>
        </Card>
    );
}

function OrderRow({ order, selected, onSelect }: { order: OrderCard; selected: boolean; onSelect: () => void }) {
    const status = ORDER_STATUS[order.status];
    const step = stepOf(order.status);
    const { picked, total } = pickProgress(order);
    const { t } = useI18n();

    return (
        <button
            type="button"
            onClick={onSelect}
            className={`w-full rounded-xl px-3 py-2 text-left transition ${
                selected ? 'bg-blue-50 ring-1 ring-blue-200' : 'hover:bg-slate-50'
            }`}
        >
            <div className="flex items-center justify-between gap-2">
                <span className="font-mono text-xs font-bold text-slate-900">{order.code}</span>
                <Badge {...(order.awaitingRelease ? AWAITING : status)} />
            </div>
            <div className="mt-0.5 flex items-center justify-between gap-2 text-[11px] text-slate-500">
                <span className="truncate">
                    {order.customer} · {order.city}
                </span>
                <span className="shrink-0">
                    {order.status === 'picking' ? t('orders.units_picked', { picked, total }) : order.warehouse}
                </span>
            </div>
            {order.status !== 'cancelled' && (
                <div className="mt-1.5 flex gap-1">
                    {ORDER_FLOW.map((flow, index) => (
                        <span
                            key={flow}
                            className={`h-1 flex-1 rounded-full ${
                                index < step || order.status === 'shipped'
                                    ? 'bg-blue-600'
                                    : index === step
                                      ? 'bg-blue-300'
                                      : 'bg-slate-200'
                            }`}
                        />
                    ))}
                </div>
            )}
        </button>
    );
}

/**
 * Reloads the stock props once an order's units leave their slots, which happens as it is packed,
 * so the racks and KPIs follow. Frames can skip a status, so any jump past `packed` counts.
 */
function useStockReload(orders: OrderCard[]) {
    const seen = useRef(new Map<string, OrderStatus>());

    useEffect(() => {
        const packed = stepOf('packed');
        let changed = false;
        for (const order of orders) {
            const before = seen.current.get(order.code);
            if (before !== undefined && stepOf(before) < packed && stepOf(order.status) >= packed) changed = true;
            seen.current.set(order.code, order.status);
        }
        if (changed) router.reload({ only: ['locations'] });
    }, [orders]);
}

/** Reloads the stock props as each delivered pallet lands in its slot, so the racks fill up. */
function useReceiptReload(receipts: ReceiptCard[]) {
    const posted = receipts.reduce((sum, receipt) => sum + receipt.pallets.filter((pallet) => pallet.posted).length, 0);
    const seen = useRef<number | null>(null);

    useEffect(() => {
        if (seen.current !== null && posted > seen.current) router.reload({ only: ['locations'] });
        seen.current = posted;
    }, [posted]);
}

import { Check, CircleDashed } from 'lucide-react';

import { useWarehouseStore } from '../../../hooks/useWarehouseStore';
import { useI18n } from '../../../lib/i18n';
import {
    palletPlace,
    putawayProgress,
    RECEIPT_FLOW,
    RECEIPT_STATUS,
    receiptStep,
} from '../../../lib/waretrack/receipts';
import type { ReceiptCard, SelectionKind } from '../../../types/waretrack';
import { Badge, ProgressBar } from './ui';

export function ReceiptDetails({ receipt }: { receipt: ReceiptCard }) {
    const select = useWarehouseStore((state) => state.select);
    const { label, tone } = RECEIPT_STATUS[receipt.status];
    const { stored, total } = putawayProgress(receipt);
    const step = receiptStep(receipt.status);
    const { t, tx } = useI18n();

    const people: { kind: SelectionKind; id: string | null; role: string }[] = [
        { kind: 'truck', id: receipt.truck, role: 'kind.truck' },
        { kind: 'dock', id: receipt.dock, role: 'kind.dock' },
        { kind: 'picker', id: receipt.checker, role: 'receipt.checker' },
        { kind: 'forklift', id: receipt.forklift, role: 'kind.forklift' },
    ];

    return (
        <>
            <div className="flex items-center justify-between gap-2">
                <Badge label={label} tone={tone} />
                <span className="truncate text-xs text-slate-500">{receipt.supplier}</span>
            </div>
            {receipt.note && <p className="rounded-xl bg-amber-50 p-3 text-xs text-amber-800">{tx(receipt.note)}</p>}

            {receipt.status !== 'cancelled' && (
                <ol className="space-y-1.5">
                    {RECEIPT_FLOW.map((flow, index) => {
                        const done = index < step || receipt.status === 'stored';
                        const now = index === step && receipt.status !== 'stored';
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
                                    {t(`receipt.step.${flow}`)}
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
                        <span className="font-semibold text-slate-700">{t('receipt.putaway')}</span>
                        <span className="text-slate-500">{t('receipt.pallets_stored', { stored, total })}</span>
                    </div>
                    <ProgressBar
                        value={(stored / total) * 100}
                        tone={stored === total ? 'bg-emerald-500' : 'bg-blue-500'}
                    />
                    <ul className="space-y-0.5">
                        {receipt.pallets.map((pallet) => (
                            <li key={pallet.number}>
                                <button
                                    type="button"
                                    onClick={() => select({ kind: 'location', id: pallet.location })}
                                    className="flex w-full items-center justify-between gap-2 rounded-md px-1.5 py-0.5 text-[11px] transition hover:bg-slate-50"
                                >
                                    <span className="flex items-center gap-1.5 font-mono text-slate-700">
                                        <span
                                            className={`size-1.5 rounded-full ${
                                                pallet.stored
                                                    ? 'bg-emerald-500'
                                                    : pallet.staged
                                                      ? 'bg-blue-500'
                                                      : 'bg-slate-300'
                                            }`}
                                        />
                                        {pallet.location}
                                    </span>
                                    <span className="truncate text-slate-500">
                                        {pallet.quantity}× {pallet.sku} · {t(palletPlace(pallet))}
                                    </span>
                                </button>
                            </li>
                        ))}
                    </ul>
                </div>
            )}

            <div className="space-y-1">
                <p className="text-xs font-semibold text-slate-700">{t('receipt.lines')}</p>
                {receipt.lines.map((line) => (
                    <div key={line.sku} className="flex justify-between gap-2 text-[11px]">
                        <span className="truncate text-slate-600">
                            {line.name} <span className="font-mono text-slate-400">{line.lot}</span>
                        </span>
                        <span className="shrink-0 font-mono text-slate-500">
                            {t('receipt.line_count', {
                                counted: line.counted ?? '—',
                                expected: line.expected,
                            })}
                        </span>
                    </div>
                ))}
            </div>
        </>
    );
}

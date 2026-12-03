import { useI18n } from '../../../lib/i18n';
import { putawayProgress, RECEIPT_FLOW, RECEIPT_STATUS, receiptStep } from '../../../lib/waretrack/receipts';
import type { ReceiptCard } from '../../../types/waretrack';
import { Badge } from './ui';

export function ReceiptRow({
    receipt,
    selected,
    onSelect,
}: {
    receipt: ReceiptCard;
    selected: boolean;
    onSelect: () => void;
}) {
    const step = receiptStep(receipt.status);
    const { stored, total } = putawayProgress(receipt);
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
                <span className="font-mono text-xs font-bold text-slate-900">{receipt.code}</span>
                <Badge {...RECEIPT_STATUS[receipt.status]} />
            </div>
            <div className="mt-0.5 flex items-center justify-between gap-2 text-[11px] text-slate-500">
                <span className="truncate">{receipt.supplier}</span>
                <span className="shrink-0">
                    {receipt.status === 'putaway'
                        ? t('receipt.pallets_stored', { stored, total })
                        : `${receipt.warehouse}${receipt.dock ? ` · ${receipt.dock}` : ''}`}
                </span>
            </div>
            {receipt.status !== 'cancelled' && (
                <div className="mt-1.5 flex gap-1">
                    {RECEIPT_FLOW.map((flow, index) => (
                        <span
                            key={flow}
                            className={`h-1 flex-1 rounded-full ${
                                index < step || receipt.status === 'stored'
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

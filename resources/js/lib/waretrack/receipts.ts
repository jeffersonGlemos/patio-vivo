import type { ReceiptCard, ReceiptPallet, ReceiptStatus } from '../../types/waretrack';
import type { Tone } from './yard';

/** Labels are translation keys. */
export const RECEIPT_STATUS: Record<ReceiptStatus, { label: string; tone: Tone }> = {
    scheduled: { label: 'receipt.status.scheduled', tone: 'slate' },
    unloading: { label: 'receipt.status.unloading', tone: 'blue' },
    checking: { label: 'receipt.status.checking', tone: 'amber' },
    putaway: { label: 'receipt.status.putaway', tone: 'indigo' },
    stored: { label: 'receipt.status.stored', tone: 'emerald' },
    cancelled: { label: 'receipt.status.cancelled', tone: 'slate' },
};

/** The way every delivery goes; one with no room anywhere is cancelled before it starts. */
export const RECEIPT_FLOW: ReceiptStatus[] = ['scheduled', 'unloading', 'checking', 'putaway', 'stored'];

export const receiptStep = (status: ReceiptStatus): number => RECEIPT_FLOW.indexOf(status);

export const isReceiving = (receipt: ReceiptCard): boolean =>
    receipt.status !== 'stored' && receipt.status !== 'cancelled';

/** Where a pallet is right now, as a translation key. */
export function palletPlace(pallet: ReceiptPallet): string {
    if (pallet.stored) return 'receipt.pallet.stored';
    if (pallet.taken) return 'receipt.pallet.on_forklift';
    if (pallet.staged) return 'receipt.pallet.staged';
    return 'receipt.pallet.on_truck';
}

/** Pallets set down in their slots, out of all of them. */
export function putawayProgress(receipt: ReceiptCard): { stored: number; total: number } {
    return {
        stored: receipt.pallets.filter((pallet) => pallet.stored).length,
        total: receipt.pallets.length,
    };
}

/** The slots the receipt fills, mapped to whether their pallet has landed. */
export const receiptSlots = (receipt: ReceiptCard | null): Map<string, boolean> | null =>
    receipt ? new Map(receipt.pallets.map((pallet) => [pallet.location, pallet.stored])) : null;

/** Pallets waiting at each dock's staging area: off the truck, not yet taken to their slot. */
export function stagedAt(receipts: ReceiptCard[]): Map<string, number> {
    const staged = new Map<string, number>();
    for (const receipt of receipts) {
        if (!receipt.dock) continue;
        const waiting = receipt.pallets.filter((pallet) => pallet.staged && !pallet.taken).length;
        if (waiting > 0) staged.set(receipt.dock, (staged.get(receipt.dock) ?? 0) + waiting);
    }

    return staged;
}

/** Announces a supplier's delivery; receiving starts on the server and the stream carries it. */
export async function announceReceipt(warehouse: string, failed: (status: number) => string): Promise<string> {
    const token = document.cookie.match(/(?:^|; )XSRF-TOKEN=([^;]+)/)?.[1];
    const response = await fetch('/waretrack/receipts', {
        method: 'POST',
        headers: {
            'Content-Type': 'application/json',
            Accept: 'application/json',
            ...(token ? { 'X-XSRF-TOKEN': decodeURIComponent(token) } : {}),
        },
        body: JSON.stringify({ warehouse }),
    });
    if (!response.ok) throw new Error(failed(response.status));

    const { id } = (await response.json()) as { id: number };
    return `REC-${String(id).padStart(5, '0')}`;
}

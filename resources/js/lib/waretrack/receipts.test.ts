import { describe, expect, it } from 'vitest';

import type { ReceiptCard, ReceiptPallet } from '../../types/waretrack';
import { palletPlace, putawayProgress, receiptSlots, stagedAt } from './receipts';

const pallet = (number: number, place: Partial<ReceiptPallet> = {}): ReceiptPallet => ({
    number,
    location: `B-01-E-0${number}-2`,
    sku: 'HIG-5004',
    quantity: 10,
    staged: false,
    taken: false,
    stored: false,
    posted: false,
    ...place,
});

const receipt = (code: string, dock: string | null, pallets: ReceiptPallet[]): ReceiptCard => ({
    code,
    supplier: 'Fornecedor',
    warehouse: 'WH-B',
    status: 'putaway',
    note: null,
    dock,
    truck: null,
    forklift: null,
    checker: null,
    createdAt: '2026-12-02T00:00:00Z',
    storedAt: null,
    lines: [],
    pallets,
});

describe('a delivery', () => {
    it('follows each pallet from the truck to its slot', () => {
        expect(palletPlace(pallet(1))).toBe('receipt.pallet.on_truck');
        expect(palletPlace(pallet(1, { staged: true }))).toBe('receipt.pallet.staged');
        expect(palletPlace(pallet(1, { staged: true, taken: true }))).toBe('receipt.pallet.on_forklift');
        expect(palletPlace(pallet(1, { staged: true, taken: true, stored: true }))).toBe('receipt.pallet.stored');
    });

    it('counts the pallets waiting at each staging area, across deliveries', () => {
        const staged = stagedAt([
            receipt('REC-1', 'D-04', [pallet(1, { staged: true }), pallet(2, { staged: true, taken: true })]),
            receipt('REC-2', 'D-04', [pallet(1, { staged: true })]),
            receipt('REC-3', null, [pallet(1, { staged: true })]),
        ]);

        expect([...staged]).toEqual([['D-04', 2]]);
    });

    it('maps its slots to whether their pallet has landed', () => {
        const delivery = receipt('REC-1', 'D-04', [pallet(1, { stored: true }), pallet(2)]);

        expect(putawayProgress(delivery)).toEqual({ stored: 1, total: 2 });
        expect(receiptSlots(delivery)?.get('B-01-E-01-2')).toBe(true);
        expect(receiptSlots(delivery)?.get('B-01-E-02-2')).toBe(false);
        expect(receiptSlots(null)).toBeNull();
    });
});

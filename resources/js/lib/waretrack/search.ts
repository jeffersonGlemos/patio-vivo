import type {
    ActorPlan,
    OrderCard,
    ReceiptCard,
    Selection,
    SelectionKind,
    Site,
    StorageSlot,
} from '../../types/waretrack';
import { type I18n, useLang } from '../i18n';
import { dockName, WAREHOUSE_KIND, warehouseName } from './yard';

export interface SearchResult extends Selection {
    label: string;
    detail: string;
    badge: string;
}

/** Translation keys for each result's badge. */
const BADGE: Record<SelectionKind, string> = {
    truck: 'kind.truck',
    dock: 'kind.dock',
    forklift: 'kind.forklift',
    warehouse: 'kind.warehouse',
    location: 'kind.location',
    picker: 'kind.picker',
    order: 'kind.order',
    receipt: 'kind.receipt',
};

const normalize = (text: string) => text.normalize('NFD').replace(/[̀-ͯ]/g, '').toLowerCase();

const slotMatches = (slot: StorageSlot, needle: string) =>
    normalize(slot.code).includes(needle) ||
    slot.lines.some((line) => normalize(line.sku).includes(needle) || normalize(line.name).includes(needle));

let cached: { locations: StorageSlot[]; needle: string; codes: Set<string> } | null = null;

/** The slots a search matches, by code or by the products they hold; `null` when nothing is searched. */
export function matchingSlots(locations: StorageSlot[], query: string): Set<string> | null {
    const needle = normalize(query.trim());
    if (needle === '') return null;
    if (cached?.locations === locations && cached.needle === needle) return cached.codes;

    const codes = new Set(locations.filter((slot) => slotMatches(slot, needle)).map((slot) => slot.code));
    cached = { locations, needle, codes };

    return codes;
}

function objectIndex(i18n: I18n, site: Site, actors: ActorPlan[]): (SearchResult & { haystack: string })[] {
    const entry = (kind: SelectionKind, id: string, label: string, detail: string, ...extra: string[]) => ({
        kind,
        id,
        label,
        detail,
        badge: i18n.t(BADGE[kind]),
        haystack: normalize([id, label, detail, ...extra].join(' ')),
    });

    return [
        ...actors.map((actor) =>
            entry(
                actor.kind,
                actor.code,
                `${actor.code} · ${actor.name}`,
                actor.mission ? i18n.tx(actor.mission.label) : i18n.t('search.no_mission'),
                actor.detail ?? '',
            ),
        ),
        ...site.docks.map((dock) =>
            entry('dock', dock.code, dockName(i18n, dock.code), warehouseName(i18n, dock.warehouse), dock.name),
        ),
        ...site.warehouses.map((warehouse) =>
            entry(
                'warehouse',
                warehouse.code,
                warehouseName(i18n, warehouse.code, warehouse.name),
                i18n.t(WAREHOUSE_KIND[warehouse.kind]),
                warehouse.name,
            ),
        ),
    ];
}

/** Each product found points at the slot holding most of it, so picking it flies there. */
function productResults(i18n: I18n, locations: StorageSlot[], needle: string): SearchResult[] {
    const products = new Map<string, { name: string; best: StorageSlot; most: number; slots: number }>();

    for (const slot of locations) {
        for (const line of slot.lines) {
            if (!normalize(line.sku).includes(needle) && !normalize(line.name).includes(needle)) continue;
            const product = products.get(line.sku);
            if (!product) {
                products.set(line.sku, { name: line.name, best: slot, most: line.quantity, slots: 1 });
                continue;
            }
            product.slots += 1;
            if (line.quantity > product.most) Object.assign(product, { best: slot, most: line.quantity });
        }
    }

    return [...products].map(([sku, product]) => ({
        kind: 'location',
        id: product.best.code,
        label: product.name,
        detail: `${sku} · ${i18n.t(product.slots === 1 ? 'search.slot' : 'search.slots', { count: product.slots })}`,
        badge: i18n.t('search.product'),
    }));
}

export function search(
    site: Site,
    locations: StorageSlot[],
    actors: ActorPlan[],
    query: string,
    orders: OrderCard[],
    i18n: I18n,
    receipts: ReceiptCard[] = [],
): SearchResult[] {
    const needle = normalize(query.trim());
    if (needle === '') return [];

    const slots = locations
        .filter((slot) => normalize(slot.code).includes(needle))
        .map((slot) => ({
            kind: 'location' as const,
            id: slot.code,
            label: slot.code,
            detail: slot.lines[0]?.name ?? i18n.t('slot.empty'),
            badge: i18n.t(BADGE.location),
        }));

    const orderResults = orders
        .filter((order) => normalize(`${order.code} ${order.customer} ${order.city}`).includes(needle))
        .map((order) => ({
            kind: 'order' as const,
            id: order.code,
            label: order.code,
            detail: `${order.customer} · ${order.city}`,
            badge: i18n.t(BADGE.order),
        }));

    const receiptResults = receipts
        .filter((receipt) => normalize(`${receipt.code} ${receipt.supplier}`).includes(needle))
        .map((receipt) => ({
            kind: 'receipt' as const,
            id: receipt.code,
            label: receipt.code,
            detail: receipt.supplier,
            badge: i18n.t(BADGE.receipt),
        }));

    return [
        ...orderResults,
        ...receiptResults,
        ...objectIndex(i18n, site, actors)
            .filter((entry) => entry.haystack.includes(needle))
            .map(({ haystack: _haystack, ...result }) => result),
        ...productResults(i18n, locations, needle),
        ...slots,
    ];
}

export function matchesSearch(
    site: Site,
    locations: StorageSlot[],
    actors: ActorPlan[],
    kind: SelectionKind,
    id: string,
    query: string,
): boolean {
    const slots = matchingSlots(locations, query);
    if (slots === null) return true;
    if (kind === 'location') return slots.has(id);
    if (kind === 'warehouse' && locations.some((slot) => slot.warehouse === id && slots.has(slot.code))) return true;

    const needle = normalize(query.trim());
    // Dimming follows the language too, but needn't re-render when it changes.
    return objectIndex(useLang.getState().i18n, site, actors).some(
        (entry) => entry.kind === kind && entry.id === id && entry.haystack.includes(needle),
    );
}

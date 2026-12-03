import type { OrderCard, OrderStatus } from '../../types/waretrack';
import type { Tone } from './yard';

/** Labels are translation keys. */
export const ORDER_STATUS: Record<OrderStatus, { label: string; tone: Tone }> = {
    received: { label: 'order.status.received', tone: 'slate' },
    reserved: { label: 'order.status.reserved', tone: 'indigo' },
    picking: { label: 'order.status.picking', tone: 'amber' },
    packed: { label: 'order.status.packed', tone: 'indigo' },
    loading: { label: 'order.status.loading', tone: 'blue' },
    shipped: { label: 'order.status.shipped', tone: 'emerald' },
    cancelled: { label: 'order.status.cancelled', tone: 'slate' },
};

/** The way every order goes, in order; cancelled orders leave it after the reservation. */
export const ORDER_FLOW: OrderStatus[] = ['received', 'reserved', 'picking', 'packed', 'loading', 'shipped'];

export const stepOf = (status: OrderStatus): number => ORDER_FLOW.indexOf(status);

export const isOpen = (order: OrderCard): boolean => order.status !== 'shipped' && order.status !== 'cancelled';

/** Units across the order, and how many have been picked so far. */
export function pickProgress(order: OrderCard): { picked: number; total: number } {
    let picked = 0;
    let total = 0;
    for (const task of order.tasks) {
        total += task.quantity;
        if (task.picked) picked += task.quantity;
    }

    return { picked, total };
}

/** The order's slots, mapped to whether the picker has been there yet. */
export const orderSlots = (order: OrderCard | null): Map<string, boolean> | null =>
    order ? new Map(order.tasks.map((task) => [task.location, task.picked])) : null;

/** Generates an order for a warehouse; fulfilment starts on the server and the stream carries it. */
export async function generateOrder(warehouse: string, failed: (status: number) => string): Promise<string> {
    const token = document.cookie.match(/(?:^|; )XSRF-TOKEN=([^;]+)/)?.[1];
    const response = await fetch('/waretrack/orders', {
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
    return `PED-${String(id).padStart(5, '0')}`;
}

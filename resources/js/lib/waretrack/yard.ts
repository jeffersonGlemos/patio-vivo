import type {
    ActorPlan,
    ActorState,
    FleetFrame,
    Phase,
    Route,
    Site,
    SiteDock,
    StorageSlot,
} from '../../types/waretrack';
import type { I18n, Text } from '../i18n';
import { elapsedS } from './motion';

export type Tone = 'slate' | 'blue' | 'amber' | 'emerald' | 'indigo';

/** Labels are translation keys. */
export const PHASE: Record<Phase, { label: string; tone: Tone }> = {
    pending: { label: 'phase.pending', tone: 'slate' },
    moving: { label: 'phase.moving', tone: 'blue' },
    dwelling: { label: 'phase.dwelling', tone: 'amber' },
    arrived: { label: 'phase.arrived', tone: 'slate' },
};

/** Paused from the control room: the actor holds still where it is until resumed. */
export const isPaused = (actor: ActorPlan | undefined): boolean => Boolean(actor?.mission?.pausedAt);

/** The badge for what an actor is doing, a pause outranking the phase it froze in. */
export const phaseBadge = (actor: ActorPlan | undefined, live: ActorState | undefined): { label: string; tone: Tone } =>
    isPaused(actor) ? { label: 'phase.paused', tone: 'amber' } : PHASE[live?.phase ?? 'arrived'];

export const WAREHOUSE_KIND = {
    dry: 'warehouse.kind.dry',
    crossdock: 'warehouse.kind.crossdock',
    cold: 'warehouse.kind.cold',
} as const;

/** Warehouse names are translated by code; the database name is the fallback. */
export function warehouseName(i18n: I18n, code: string, fallback?: string): string {
    const key = `warehouse.name.${code}`;
    const name = i18n.t(key);
    return name === key ? (fallback ?? code) : name;
}

export const dockName = (i18n: I18n, code: string): string => i18n.t('dock.name', { number: code.replace(/^D-/, '') });

/** What an actor is doing right now, worded from its phase and the stop it is at or heading to. */
export function statusOf(i18n: I18n, actor: ActorPlan | undefined, live: ActorState | undefined): string {
    const mission = actor?.mission;
    if (mission?.pausedAt) return i18n.t('status.paused', { label: mission.label });
    if (!live || !mission) return i18n.t('status.idle');

    const stop = live.stop === null ? undefined : mission.route.stops[live.stop];
    switch (live.phase) {
        case 'pending':
            return i18n.t('status.pending');
        case 'dwelling':
            return stop ? i18n.tx(stop.label) : i18n.t('status.idle');
        case 'moving':
            return stop
                ? i18n.t('status.on_the_way', { label: stop.label })
                : i18n.t('status.en_route', { label: mission.label });
        default:
            return i18n.t('status.idle');
    }
}

export const liveOf = (frame: FleetFrame | null, code: string): ActorState | undefined =>
    frame?.actors.find((actor) => actor.code === code);

/** When the actor reaches a stop and when it leaves, in seconds of mission time. */
export function stopWindow(route: Route, speed: number, index: number): { arriveS: number; departS: number } {
    let clock = 0;
    let travelled = 0;

    for (const [at, stop] of route.stops.entries()) {
        clock += (stop.distance - travelled) / speed;
        travelled = stop.distance;
        if (at === index) return { arriveS: clock, departS: clock + stop.dwellS };
        clock += stop.dwellS;
    }

    return { arriveS: clock, departS: clock };
}

export type DockPhase = 'free' | 'arriving' | 'occupied';

export interface DockState {
    dock: SiteDock;
    phase: DockPhase;
    truck: ActorPlan | null;
    label: Text | null;
    /** Seconds until the truck arrives, or until it leaves the bay. */
    remainingS: number;
    /** How far through its time at the bay the truck is, 0 to 1. */
    progress: number;
    /** The pallets the forklift has moved through this dock's door for the truck at the bay. */
    work: DockWork | null;
}

export interface DockWork {
    operation: 'loading' | 'unloading';
    forklift: string;
    done: number;
    total: number;
}

/** Whether a stored text names `value`, as a parameter or in plain text. */
const mentions = (text: Text, value: string): boolean =>
    typeof text === 'string'
        ? text.includes(value)
        : Object.values(text.params ?? {}).some((param) => mentions(param, value));

/** Pallets in the trailer right now: those loaded so far, or those not yet unloaded. */
export const palletsAboard = (work: DockWork): number =>
    work.operation === 'loading' ? work.done : work.total - work.done;

/**
 * The forklift serving the truck at a dock, found by its trips to the dock's door, and how many
 * of those trips it has finished. A trip counts once the forklift leaves the door.
 */
export function dockWork(dockCode: string, truckCode: string, actors: ActorPlan[], nowMs: number): DockWork | null {
    const door = `${dockCode}-DOOR`;

    for (const forklift of actors) {
        const mission = forklift.mission;
        if (forklift.kind !== 'forklift' || !mission || !mentions(mission.label, truckCode)) continue;

        const trips = mission.route.stops.flatMap((stop, index) =>
            stop.node === door && stop.load ? [{ stop, index }] : [],
        );
        if (trips.length === 0) continue;

        const elapsed = elapsedS(mission, nowMs);
        const done = trips.filter(
            ({ index }) => stopWindow(mission.route, mission.speedMps, index).departS <= elapsed,
        ).length;

        return {
            operation: trips[0].stop.load === 'drop_off' ? 'loading' : 'unloading',
            forklift: forklift.code,
            done,
            total: trips.length,
        };
    }

    return null;
}

export const DOCK_PHASE: Record<DockPhase, { label: string; tone: Tone }> = {
    free: { label: 'dock.phase.free', tone: 'emerald' },
    arriving: { label: 'dock.phase.arriving', tone: 'indigo' },
    occupied: { label: 'dock.phase.occupied', tone: 'blue' },
};

/** Each dock with the truck at its bay, or on its way to it, from the trucks' live stops. */
export function dockStates(site: Site, actors: ActorPlan[], frame: FleetFrame | null, nowMs: number): DockState[] {
    return site.docks.map((dock) => {
        for (const truck of actors) {
            const mission = truck.mission;
            const live = liveOf(frame, truck.code);
            if (truck.kind !== 'truck' || !mission || !live || live.stop === null) continue;

            const stop = mission.route.stops[live.stop];
            if (stop?.node !== `${dock.code}-BAY` || (live.phase !== 'moving' && live.phase !== 'dwelling')) continue;

            const window = stopWindow(mission.route, mission.speedMps, live.stop);
            const elapsed = elapsedS(mission, nowMs);
            const occupied = live.phase === 'dwelling';

            return {
                dock,
                phase: occupied ? 'occupied' : 'arriving',
                truck,
                label: stop.label,
                remainingS: Math.max(0, (occupied ? window.departS : window.arriveS) - elapsed),
                progress: occupied ? Math.min(1, (elapsed - window.arriveS) / Math.max(1, stop.dwellS)) : 0,
                work: dockWork(dock.code, truck.code, actors, nowMs),
            } satisfies DockState;
        }

        return {
            dock,
            phase: 'free',
            truck: null,
            label: null,
            remainingS: 0,
            progress: 0,
            work: null,
        } satisfies DockState;
    });
}

export interface Stock {
    units: number;
    usedM3: number;
    capacityM3: number;
    slots: number;
    occupied: number;
    skus: number;
}

export function stockOf(slots: StorageSlot[]): Stock {
    const skus = new Set<string>();
    let units = 0;
    let usedM3 = 0;
    let capacityM3 = 0;
    let occupied = 0;

    for (const slot of slots) {
        usedM3 += slot.usedM3;
        capacityM3 += slot.capacityM3;
        if (slot.lines.length > 0) occupied += 1;
        for (const line of slot.lines) {
            units += line.quantity;
            skus.add(line.sku);
        }
    }

    return { units, usedM3, capacityM3, slots: slots.length, occupied, skus: skus.size };
}

/** Trucks off the highway, inside the site's loop road. */
export const onSite = (live: ActorState | undefined): boolean =>
    live !== undefined && Math.abs(live.x) <= 46 && live.y <= 30;

export function duration(seconds: number): string {
    const total = Math.max(0, Math.round(seconds));
    const minutes = Math.floor(total / 60);
    if (minutes >= 60) return `${Math.floor(minutes / 60)} h ${minutes % 60} min`;
    if (minutes > 0) return `${minutes} min ${total % 60} s`;

    return `${total} s`;
}

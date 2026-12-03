import { describe, expect, it } from 'vite-plus/test';

import type { ActorPlan, FleetFrame, Site } from '../../types/waretrack';
import { stateAt } from './motion';
import { makeI18n } from '../i18n';
import { dockStates, dockWork, palletsAboard, phaseBadge, statusOf, stopWindow } from './yard';

const route = {
    path: [
        [0, 0],
        [0, 20],
    ] as [number, number][],
    stops: [{ distance: 20, dwellS: 100, label: 'Descarregando na Doca 01', node: 'D-01-BAY' }],
    reversed: [],
};
const startedAt = '2026-12-02T12:00:00.000Z';
const start = Date.parse(startedAt);

const truck: ActorPlan = {
    code: 'TRK-1',
    kind: 'truck',
    name: 'Volvo',
    detail: null,
    homeX: null,
    homeY: null,
    maxSpeedMps: 2,
    mission: {
        code: 'MIS-1',
        purpose: 'test',
        label: 'Teste',
        route,
        speedMps: 2,
        startedAt,
        pausedAt: null,
        pausedMs: 0,
        cancelledAt: null,
    },
};
const site: Site = {
    warehouses: [],
    docks: [
        { code: 'D-01', name: 'Doca 01', warehouse: 'WH-A' },
        { code: 'D-02', name: 'Doca 02', warehouse: 'WH-A' },
    ],
};

const frameAt = (seconds: number): FleetFrame => ({
    revision: 1,
    serverTime: start + seconds * 1000,
    actors: [{ code: 'TRK-1', mission: 'MIS-1', ...stateAt(route, 2, seconds) }],
    system: {
        app: { cpu: 0, memoryMb: 0 },
        reverb: null,
        hostCpu: 0,
        hostMemoryUsedMb: 0,
        hostMemoryTotalMb: 0,
        cores: 1,
    },
});

describe('dockStates', () => {
    it('shows a truck on its way to the bay as arriving', () => {
        const [first, second] = dockStates(site, [truck], frameAt(4), start + 4000);

        expect(first).toMatchObject({ phase: 'arriving', remainingS: 6 });
        expect(first?.truck?.code).toBe('TRK-1');
        expect(second?.phase).toBe('free');
    });

    it('occupies the dock while the truck dwells at the bay', () => {
        const [first] = dockStates(site, [truck], frameAt(60), start + 60_000);

        expect(first).toMatchObject({ phase: 'occupied', remainingS: 50, progress: 0.5 });
    });

    it('frees the dock once the truck leaves', () => {
        expect(dockStates(site, [truck], frameAt(200), start + 200_000)[0]?.phase).toBe('free');
    });
});

describe('stopWindow', () => {
    it('spans the drive to the stop and its dwell', () => {
        expect(stopWindow(route, 2, 0)).toEqual({ arriveS: 10, departS: 110 });
    });
});

describe('dockWork', () => {
    // Two loading trips: staging (10 m away) then the door, each leg 10 s at 1 m/s plus its dwell.
    const forklift: ActorPlan = {
        ...truck,
        code: 'FL-1',
        kind: 'forklift',
        mission: {
            ...truck.mission!,
            label: { key: 'stop.forklift_loading', params: { truck: 'TRK-1', dock: '01' } },
            speedMps: 1,
            route: {
                path: [
                    [0, 0],
                    [0, 10],
                    [0, 20],
                    [0, 10],
                    [0, 20],
                ],
                stops: [
                    { distance: 10, dwellS: 5, label: 'Retirando', node: 'D-01-STG', load: 'pick_up' },
                    { distance: 20, dwellS: 5, label: 'Carregando', node: 'D-01-DOOR', load: 'drop_off' },
                    { distance: 30, dwellS: 5, label: 'Retirando', node: 'D-01-STG', load: 'pick_up' },
                    { distance: 40, dwellS: 5, label: 'Carregando', node: 'D-01-DOOR', load: 'drop_off' },
                ],
                reversed: [],
            },
        },
    };

    it('counts the trips through the door the forklift has finished', () => {
        // The first door stop ends at 10 + 5 + 10 + 5 = 30 s.
        expect(dockWork('D-01', 'TRK-1', [forklift], start + 29_000)).toMatchObject({ done: 0, total: 2 });
        const work = dockWork('D-01', 'TRK-1', [forklift], start + 31_000);

        expect(work).toEqual({ operation: 'loading', forklift: 'FL-1', done: 1, total: 2 });
        expect(palletsAboard(work!)).toBe(1);
    });

    it('ignores forklifts working for another truck or dock', () => {
        expect(dockWork('D-01', 'TRK-9', [forklift], start)).toBeNull();
        expect(dockWork('D-02', 'TRK-1', [forklift], start)).toBeNull();
    });
});

describe('statusOf', () => {
    const i18n = makeI18n('en', {
        'stop.unloading': 'Unloading :cargo',
        'cargo.beverages': 'beverages',
        'status.on_the_way': 'On the way · :label',
        'status.idle': 'Idle',
    });
    const actor: ActorPlan = {
        ...truck,
        mission: {
            ...truck.mission!,
            route: {
                ...route,
                stops: [{ ...route.stops[0], label: { key: 'stop.unloading', params: { cargo: 'cargo.beverages' } } }],
            },
        },
    };

    it('words the stop being worked, translating nested phrases', () => {
        const live = frameAt(30).actors[0];
        expect(live.phase).toBe('dwelling');
        expect(statusOf(i18n, actor, live)).toBe('Unloading beverages');
    });

    it('says where a moving actor is heading', () => {
        expect(statusOf(i18n, actor, frameAt(1).actors[0])).toBe('On the way · Unloading beverages');
    });

    it('is idle without a mission', () => {
        expect(statusOf(i18n, { ...actor, mission: null }, undefined)).toBe('Idle');
    });
});

describe('a paused actor', () => {
    const paused: ActorPlan = { ...truck, mission: { ...truck.mission!, pausedAt: '2026-12-02T12:00:04.000Z' } };
    const i18n = makeI18n('en', { 'status.paused': 'Paused: :label', 'phase.paused': 'Paused' });

    it('wears the paused badge instead of the phase it froze in', () => {
        const live = frameAt(4).actors[0];

        expect(phaseBadge(paused, live)).toEqual({ label: 'phase.paused', tone: 'amber' });
        expect(phaseBadge(truck, live).label).toBe('phase.moving');
    });

    it('says what it was doing when it was paused', () => {
        expect(statusOf(i18n, paused, frameAt(4).actors[0])).toBe('Paused: Teste');
    });
});

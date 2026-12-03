import { create } from 'zustand';

import { publishSelection } from '../lib/waretrack/sync';
import type {
    CameraCommand,
    FleetFrame,
    FleetPlans,
    LiveStatus,
    OpsTab,
    OrderCard,
    ReceiptCard,
    Selection,
    Site,
    StorageSlot,
    Viewer,
    Watcher,
} from '../types/waretrack';

interface WarehouseState {
    site: Site;
    locations: StorageSlot[];
    fleet: FleetPlans;
    frame: FleetFrame | null;
    /** Server clock minus this browser's, smoothed over the frames received. */
    clockOffsetMs: number | null;
    selection: Selection | null;
    hovered: Selection | null;
    search: string;
    opsTab: OpsTab;
    live: LiveStatus;
    presenterSync: boolean;
    camera: { command: CameraCommand; nonce: number } | null;
    me: Viewer | null;
    /** Everyone else on the presence channel, with what they have selected. */
    watchers: Watcher[];

    setSite: (site: Site) => void;
    setLocations: (locations: StorageSlot[]) => void;
    setFleet: (fleet: FleetPlans) => void;
    setFrame: (frame: FleetFrame) => void;
    select: (selection: Selection | null, options?: { remote?: boolean }) => void;
    hover: (selection: Selection) => void;
    unhover: (selection: Selection) => void;
    setSearch: (search: string) => void;
    setOpsTab: (tab: OpsTab) => void;
    setLive: (live: LiveStatus) => void;
    togglePresenterSync: () => void;
    sendCameraCommand: (command: CameraCommand) => void;
    setMe: (me: Viewer) => void;
    setWatchers: (viewers: Viewer[]) => void;
    addWatcher: (viewer: Viewer) => void;
    removeWatcher: (viewer: Viewer) => void;
    watch: (viewer: string, selection: Selection | null) => void;
}

const tabFor: Partial<Record<Selection['kind'], OpsTab>> = {
    truck: 'trucks',
    dock: 'docks',
    forklift: 'forklifts',
    picker: 'pickers',
};

/** The server's clock, as this browser best knows it. */
export const serverNow = (): number => Date.now() + (useWarehouseStore.getState().clockOffsetMs ?? 0);

export const sameSelection = (a: Selection | null, b: Selection | null): boolean =>
    a?.kind === b?.kind && a?.id === b?.id;

export const useWarehouseStore = create<WarehouseState>()((set, get) => ({
    site: { warehouses: [], docks: [] },
    locations: [],
    fleet: { revision: 0, actors: [], orders: [], receipts: [] },
    frame: null,
    clockOffsetMs: null,
    selection: null,
    hovered: null,
    search: '',
    opsTab: 'docks',
    live: 'connecting',
    presenterSync: true,
    camera: null,
    me: null,
    watchers: [],

    setSite: (site) => set({ site }),
    setLocations: (locations) => set({ locations }),
    setFleet: (fleet) => {
        if (fleet.revision !== get().fleet.revision) set({ fleet });
    },
    setFrame: (frame) => {
        const sample = frame.serverTime - Date.now();
        const previous = get().clockOffsetMs;
        // Network delay only ever makes a sample too small, so lean towards the largest seen...
        const clockOffsetMs = previous === null ? sample : Math.max(sample, previous * 0.9 + sample * 0.1);
        set({ frame, clockOffsetMs });
    },

    select: (selection, options) => {
        const { selection: current, presenterSync, opsTab } = get();
        if (sameSelection(current, selection)) return;

        set({ selection, opsTab: (selection && tabFor[selection.kind]) ?? opsTab });

        // Only this screen's own choices ask the others to follow; echoing remote ones makes them bounce.
        if (!options?.remote) publishSelection(selection, { follow: presenterSync });
    },

    hover: (hovered) => set({ hovered }),
    unhover: (selection) => {
        if (sameSelection(get().hovered, selection)) set({ hovered: null });
    },

    setSearch: (search) => set({ search }),
    setOpsTab: (opsTab) => set({ opsTab }),
    setLive: (live) => set({ live }),
    togglePresenterSync: () => set((state) => ({ presenterSync: !state.presenterSync })),
    sendCameraCommand: (command) => set((state) => ({ camera: { command, nonce: (state.camera?.nonce ?? 0) + 1 } })),
    setMe: (me) => set({ me }),
    setWatchers: (viewers) =>
        set((state) => ({
            watchers: viewers
                .filter((viewer) => viewer.id !== state.me?.id)
                .map((viewer) => ({ ...viewer, selection: null })),
        })),
    addWatcher: (viewer) =>
        set((state) =>
            viewer.id === state.me?.id || state.watchers.some((w) => w.id === viewer.id)
                ? state
                : { watchers: [...state.watchers, { ...viewer, selection: null }] },
        ),
    removeWatcher: (viewer) => set((state) => ({ watchers: state.watchers.filter((w) => w.id !== viewer.id) })),
    watch: (viewer, selection) =>
        set((state) => ({ watchers: state.watchers.map((w) => (w.id === viewer ? { ...w, selection } : w)) })),
}));

/** The warehouse whose interior is open: the selected building, or the one holding the selected slot. */
export function useInterior(): string | null {
    return useWarehouseStore((state) => {
        const { selection, locations } = state;
        if (selection?.kind === 'warehouse') return selection.id;
        if (selection?.kind === 'order')
            return state.fleet.orders.find((order) => order.code === selection.id)?.warehouse ?? null;
        if (selection?.kind === 'receipt')
            return state.fleet.receipts.find((receipt) => receipt.code === selection.id)?.warehouse ?? null;
        if (selection?.kind === 'location')
            return locations.find((slot) => slot.code === selection.id)?.warehouse ?? null;
        return null;
    });
}

export function useSelectedSlot(): StorageSlot | null {
    return useWarehouseStore((state) => {
        const { selection, locations } = state;
        return selection?.kind === 'location' ? (locations.find((slot) => slot.code === selection.id) ?? null) : null;
    });
}

export function useSelectedOrder(): OrderCard | null {
    return useWarehouseStore((state) => {
        const { selection, fleet } = state;
        return selection?.kind === 'order' ? (fleet.orders.find((order) => order.code === selection.id) ?? null) : null;
    });
}

export function useSelectedReceipt(): ReceiptCard | null {
    return useWarehouseStore((state) => {
        const { selection, fleet } = state;
        return selection?.kind === 'receipt'
            ? (fleet.receipts.find((receipt) => receipt.code === selection.id) ?? null)
            : null;
    });
}

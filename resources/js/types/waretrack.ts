import type { Text } from '../lib/i18n';

export type WarehouseKind = 'dry' | 'crossdock' | 'cold';

export interface SiteWarehouse {
    code: string;
    name: string;
    kind: WarehouseKind;
    tempMinC: number | null;
    tempMaxC: number | null;
}

export interface SiteDock {
    code: string;
    name: string;
    warehouse: string;
}

/** The site's fixed layout, read from the database. */
export interface Site {
    warehouses: SiteWarehouse[];
    docks: SiteDock[];
}

export type SelectionKind = 'truck' | 'dock' | 'warehouse' | 'forklift' | 'location' | 'picker' | 'order' | 'receipt';

export interface Stop {
    distance: number;
    dwellS: number;
    label: Text;
    /** The network node the stop is at, such as `D-02-BAY`. */
    node?: string | null;
    load?: 'pick_up' | 'drop_off';
}

/** A mission's polyline on the floor plan, with its stops and the stretches driven in reverse. */
export interface Route {
    path: [number, number][];
    stops: Stop[];
    reversed: [number, number][];
}

export type Phase = 'pending' | 'moving' | 'dwelling' | 'arrived';

export interface Motion {
    x: number;
    y: number;
    heading: number;
    distance: number;
    phase: Phase;
    stop: number | null;
    progress: number;
    remainingS: number;
}

export type ActorKind = 'truck' | 'forklift' | 'picker';

export interface MissionPlan {
    code: string;
    purpose: string;
    label: Text;
    route: Route;
    speedMps: number;
    startedAt: string;
    pausedAt: string | null;
    pausedMs: number;
    cancelledAt: string | null;
}

export interface ActorPlan {
    code: string;
    kind: ActorKind;
    name: string;
    detail: string | null;
    homeX: number | null;
    homeY: number | null;
    maxSpeedMps: number;
    mission: MissionPlan | null;
}

export interface FleetPlans {
    revision: number;
    actors: ActorPlan[];
    orders: OrderCard[];
    receipts: ReceiptCard[];
}

export type ReceiptStatus = 'scheduled' | 'unloading' | 'checking' | 'putaway' | 'stored' | 'cancelled';

export interface ReceiptLine {
    sku: string;
    name: string;
    lot: string;
    expected: number;
    /** Units given a slot; the rest had nowhere to go and stay on the truck. */
    planned: number;
    counted: number | null;
}

/** One pallet's whereabouts: on the truck, in the staging area, on the forklift, or in its slot. */
export interface ReceiptPallet {
    number: number;
    location: string;
    sku: string;
    quantity: number;
    staged: boolean;
    taken: boolean;
    stored: boolean;
    posted: boolean;
}

export interface ReceiptCard {
    code: string;
    supplier: string;
    warehouse: string;
    status: ReceiptStatus;
    note: Text | null;
    dock: string | null;
    truck: string | null;
    forklift: string | null;
    checker: string | null;
    createdAt: string;
    storedAt: string | null;
    lines: ReceiptLine[];
    pallets: ReceiptPallet[];
}

export type OrderStatus = 'received' | 'reserved' | 'picking' | 'packed' | 'loading' | 'shipped' | 'cancelled';

export interface OrderLine {
    sku: string;
    name: string;
    quantity: number;
    reserved: number;
    picked: number;
}

export interface PickTask {
    location: string;
    sku: string;
    quantity: number;
    picked: boolean;
}

export interface OrderBox {
    code: string;
    kind: string;
    fillM3: number;
    volumeM3: number;
    weightKg: number;
}

export interface OrderCard {
    code: string;
    customer: string;
    city: string;
    warehouse: string;
    status: OrderStatus;
    note: string | null;
    volumeM3: number;
    weightKg: number;
    pallets: number;
    picker: string | null;
    forklift: string | null;
    truck: string | null;
    dock: string | null;
    createdAt: string;
    shippedAt: string | null;
    /** Packed and held until the control room releases it. */
    awaitingRelease: boolean;
    lines: OrderLine[];
    tasks: PickTask[];
    boxes: OrderBox[];
}

export interface ActorState extends Motion {
    code: string;
    mission: string | null;
}

export interface ProcessLoad {
    /** Percent of one core. */
    cpu: number;
    memoryMb: number;
}

export interface SystemLoad {
    app: ProcessLoad;
    reverb: ProcessLoad | null;
    hostCpu: number;
    hostMemoryUsedMb: number;
    hostMemoryTotalMb: number;
    cores: number;
}

export interface FleetFrame {
    revision: number;
    serverTime: number;
    actors: ActorState[];
    system: SystemLoad;
}

/** A browser watching the yard, as the presence channel knows it. */
export interface Viewer {
    id: string;
    name: string;
    color: string;
}

export interface Watcher extends Viewer {
    selection: Selection | null;
}

export interface StockLine {
    sku: string;
    name: string;
    category: string;
    lot: string;
    quantity: number;
    reserved: number;
    expiresOn: string | null;
}

/** A storage slot in the site plan: `x`/`y` on the floor plan (the scene's x/z), `z` its shelf height. */
export interface StorageSlot {
    code: string;
    warehouse: string;
    aisle: number;
    side: string;
    bay: number;
    level: number;
    kind: 'picking' | 'reserve';
    x: number;
    y: number;
    z: number;
    capacityM3: number;
    maxWeightKg: number;
    usedM3: number;
    weightKg: number;
    lines: StockLine[];
}

export interface Selection {
    kind: SelectionKind;
    id: string;
}

export type OpsTab = 'docks' | 'trucks' | 'forklifts' | 'pickers';
export type CameraCommand = 'zoomIn' | 'zoomOut' | 'rotate' | 'reset';
export type LiveStatus = 'connecting' | 'live' | 'offline';

/** One line of the activity log, worded per language. */
export interface ActivityLine {
    id: number;
    kind: 'order' | 'receipt' | 'mission' | 'dock' | 'notice' | 'simulation';
    message: Text;
    subject: string | null;
    createdAt: string;
}

/** The simulation settings row, as the control room edits it. */
export interface Simulation {
    autopilot: boolean;
    autopilot_every_s: number;
    pace: number;
    manual_release: boolean;
}

export interface MissionSummary {
    code: string;
    actor: string;
    kind: string;
    order: string | null;
    purpose: string;
    label: Text;
    stops: number;
    startedAt: string;
    endsAt: string;
    pausedAt: string | null;
    cancelledAt: string | null;
}

export interface ProductRow {
    sku: string;
    name: string;
    category: string;
    storage: 'ambient' | 'chilled';
    volumeL: number;
    weightKg: number;
    quantity: number;
    reserved: number;
    slots: number;
}

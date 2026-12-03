/** Site plan in metres. The yard faces +z: docks open towards the loop road's front edge. */

export const COLORS = {
    ground: '#f1f5f9',
    pad: '#f8fafc',
    apron: '#e2e8f0',
    road: '#cbd5e1',
    marking: '#ffffff',
    royal: '#2563eb',
    royalLight: '#3b82f6',
    white: '#ffffff',
    roof: '#e2e8f0',
    slate: '#334155',
    glass: '#1e293b',
    tire: '#1f2937',
    trunk: '#9a6b4a',
    leaves: ['#4ade80', '#22c55e', '#86efac'],
    amber: '#f59e0b',
    pallet: '#d6b98c',
} as const;

/** Pallet rack geometry, matching `support::site_plan` on the server. */
export const RACK = { bay: 1.0, depth: 1.0, levelHeight: 1.2, clearHeight: 1.05 } as const;

export const CATEGORY_COLORS: Record<string, string> = {
    Bebidas: '#38bdf8',
    Mercearia: '#fbbf24',
    Limpeza: '#a78bfa',
    Pet: '#fb923c',
    Higiene: '#f472b6',
    Eletrônicos: '#64748b',
    Utilidades: '#2dd4bf',
    Ferramentas: '#f87171',
    Laticínios: '#bfdbfe',
    Frios: '#fda4af',
    Hortifruti: '#86efac',
};

export const ROAD_WIDTH = 5;
export const LOOP = { minX: -40, maxX: 40, minZ: -32, maxZ: 22, radius: 5 } as const;
export const HIGHWAY_Z = 36;
export const HIGHWAY_WIDTH = 7;
export const CONNECTOR_X = 30;

export interface WarehouseLayout {
    id: string;
    position: [number, number];
    size: [number, number, number];
    docks: string[];
}

export const WAREHOUSES: WarehouseLayout[] = [
    { id: 'WH-A', position: [-17, -6], size: [22, 7, 14], docks: ['D-01', 'D-02', 'D-03'] },
    { id: 'WH-B', position: [15, -6], size: [22, 7, 14], docks: ['D-04', 'D-05', 'D-06'] },
    { id: 'WH-C', position: [-1, -23], size: [18, 5, 8], docks: [] },
];

const DOCK_OFFSETS = [-6.5, 0, 6.5];
export const DOCK_DOOR = { width: 3.4, height: 3.8 };

/** Where each dock door sits on its warehouse's front facade. */
export const DOCKS: Record<string, { x: number; z: number }> = Object.fromEntries(
    WAREHOUSES.flatMap((warehouse) =>
        warehouse.docks.map((id, index) => [
            id,
            { x: warehouse.position[0] + (DOCK_OFFSETS[index] ?? 0), z: warehouse.position[1] + warehouse.size[2] / 2 },
        ]),
    ),
);

/** Trees ring the site outside the loop road, with a few between the buildings. */
export const TREES: { position: [number, number]; scale: number }[] = (() => {
    const spots: [number, number][] = [];
    for (let x = -52; x <= 52; x += 8.5) spots.push([x, -41], [x, 28.5]);
    for (let z = -33; z <= 22; z += 8) spots.push([-50, z], [50, z]);
    spots.push([-14, -24], [-17, -27.5], [15, -26.5], [19, -23], [-36, -6], [36, -6], [-36, 10], [36, 10]);

    return spots
        .filter(([x, z]) => !(Math.abs(x - CONNECTOR_X) < 6 && z > 20))
        .map(([x, z], index) => ({ position: [x, z], scale: 0.85 + ((index * 37) % 10) / 22 }));
})();

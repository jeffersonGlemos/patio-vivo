import { Edges, Html } from '@react-three/drei';
import { useEffect, useLayoutEffect, useMemo, useState } from 'react';

import { useInterior, useWarehouseStore } from '../../../hooks/useWarehouseStore';
import { stagedAt } from '../../../lib/waretrack/receipts';
import { matchingSlots } from '../../../lib/waretrack/search';
import { useDocks } from '../../../hooks/useDocks';
import { useI18n } from '../../../lib/i18n';
import {
    dockName,
    palletsAboard,
    warehouseName,
    type DockPhase,
    type DockState,
    type DockWork,
} from '../../../lib/waretrack/yard';
import { useInteraction, Label, Mat, type InteractionState } from './interaction';
import { COLORS, DOCK_DOOR, DOCKS, WAREHOUSES, type WarehouseLayout } from './layout';
import { Racks } from './Racks';
import { track } from './registry';

/** The staging area sits this far inside the dock door, as the site plan puts it. */
const STAGING_DEPTH = 1.5;

const DOCK_LIGHT: Record<DockPhase, string> = {
    free: '#22c55e',
    arriving: '#f59e0b',
    occupied: '#2563eb',
};

export function Warehouses() {
    const docks = useDocks();
    const i18n = useI18n();

    return (
        <group>
            {WAREHOUSES.map((layout) => (
                <Warehouse key={layout.id} layout={layout} />
            ))}
            {Object.keys(DOCKS).map((id) => {
                const state = docks.find((dock) => dock.dock.code === id);
                return <Dock key={id} id={id} name={dockName(i18n, id)} dock={state} />;
            })}
        </group>
    );
}

function Warehouse({ layout }: { layout: WarehouseLayout }) {
    const { state, handlers } = useInteraction('warehouse', layout.id);
    const i18n = useI18n();
    const stored = useWarehouseStore((store) => store.site.warehouses.find((w) => w.code === layout.id)?.name);
    const name = warehouseName(i18n, layout.id, stored);
    const open = useInterior() === layout.id;
    const matches = useWarehouseStore((store) => {
        const codes = matchingSlots(store.locations, store.search);
        return codes
            ? store.locations.filter((slot) => slot.warehouse === layout.id && codes.has(slot.code)).length
            : 0;
    });
    const [x, z] = layout.position;
    const [width, height, depth] = layout.size;

    useLayoutEffect(() => {
        track({ kind: 'warehouse', id: layout.id }).set(x, height / 2, z);
    }, [layout.id, x, z, height]);

    return (
        <>
            <group position={[x, 0, z]} {...handlers}>
                {open ? (
                    <OpenShell width={width} height={height} depth={depth} />
                ) : (
                    <ClosedShell width={width} height={height} depth={depth} state={state} />
                )}
                <RoofLabel height={height} highlighted={state.selected || state.hovered || open} dimmed={state.dimmed}>
                    {matches > 0 ? `${name} · ${i18n.t('search.slots', { count: matches })}` : name}
                </RoofLabel>
            </group>
            {open && <Racks warehouse={layout.id} />}
        </>
    );
}

interface ShellProps {
    width: number;
    height: number;
    depth: number;
}

function ClosedShell({ width, height, depth, state }: ShellProps & { state: InteractionState }) {
    return (
        <>
            <mesh position={[0, height / 2, 0]} castShadow receiveShadow>
                <boxGeometry args={[width, height, depth]} />
                <Mat color={COLORS.white} state={state} />
            </mesh>
            {/* Covers the fascia's top face too: a sub-pixel strip of it aliases into a dashed line. */}
            <mesh position={[0, height + 0.17, 0]} castShadow>
                <boxGeometry args={[width + 0.12, 0.3, depth + 0.12]} />
                <Mat color={COLORS.roof} state={state} />
            </mesh>
            {/* Its top sits 2 cm above the walls so the two faces never z-fight. */}
            <mesh position={[0, height - 0.34, 0]}>
                <boxGeometry args={[width + 0.12, 0.72, depth + 0.12]} />
                <Mat color={COLORS.royal} state={state} roughness={0.6} />
            </mesh>
            {[-width / 4, width / 4].map((offset) => (
                <mesh key={offset} position={[offset, height + 0.75, -depth / 6]} castShadow>
                    <boxGeometry args={[2.2, 0.9, 1.6]} />
                    <Mat color={COLORS.roof} state={state} />
                </mesh>
            ))}
        </>
    );
}

/** X-ray view: the roof comes off and the walls turn to glass, so the racks inside show. */
function OpenShell({ width, height, depth }: ShellProps) {
    return (
        <>
            <mesh position={[0, 0.03, 0]} receiveShadow>
                <boxGeometry args={[width, 0.06, depth]} />
                <meshStandardMaterial color={COLORS.pad} roughness={0.95} />
            </mesh>
            <mesh position={[0, height / 2, 0]} raycast={() => null}>
                <boxGeometry args={[width, height, depth]} />
                <meshStandardMaterial color={COLORS.white} transparent opacity={0.07} depthWrite={false} />
                <Edges color={COLORS.royal} />
            </mesh>
        </>
    );
}

/**
 * Mounted one commit late: drei's `<Html>` can leave the first instance created during the initial
 * render empty under React 19, so the always-on labels wait until the scene has mounted.
 */
function RoofLabel({
    height,
    highlighted,
    dimmed,
    children,
}: {
    height: number;
    highlighted: boolean;
    dimmed: boolean;
    children: string;
}) {
    const [mounted, setMounted] = useState(false);
    useEffect(() => setMounted(true), []);

    if (!mounted) return null;

    return (
        <Html position={[0, height + 2.2, 0]} center zIndexRange={[10, 0]} style={{ pointerEvents: 'none' }}>
            <div
                className={`rounded-md px-2 py-0.5 text-[10px] font-semibold tracking-wide whitespace-nowrap uppercase shadow-sm transition ${
                    highlighted ? 'bg-blue-600 text-white' : 'bg-white/85 text-slate-500'
                } ${dimmed ? 'opacity-30' : ''}`}
            >
                {children}
            </div>
        </Html>
    );
}

function Dock({ id, name, dock }: { id: string; name: string; dock: DockState | undefined }) {
    const phase = dock?.phase ?? 'free';
    const { state, handlers } = useInteraction('dock', id);
    const position = DOCKS[id];

    useLayoutEffect(() => {
        if (position) track({ kind: 'dock', id }).set(position.x, DOCK_DOOR.height / 2, position.z + 1);
    }, [id, position]);

    if (!position) return null;
    const light = DOCK_LIGHT[phase];
    const work = phase === 'occupied' ? dock?.work : null;

    return (
        <group position={[position.x, 0, position.z]} {...handlers}>
            {/* Roll-up door, its frame and the dock leveler below it. */}
            <mesh position={[0, DOCK_DOOR.height / 2 + 0.6, 0.06]}>
                <boxGeometry args={[DOCK_DOOR.width + 0.4, DOCK_DOOR.height + 0.4, 0.1]} />
                <Mat color={COLORS.slate} state={state} />
            </mesh>
            <RollUpDoor open={phase === 'occupied'} state={state} />
            <mesh position={[0, 0.3, 0.45]} castShadow receiveShadow>
                <boxGeometry args={[DOCK_DOOR.width, 0.6, 0.9]} />
                <Mat color={COLORS.apron} state={state} />
            </mesh>
            {/* Status light above the door. */}
            <mesh position={[0, DOCK_DOOR.height + 1.25, 0.25]}>
                <sphereGeometry args={[0.22, 12, 12]} />
                <meshStandardMaterial color={light} emissive={light} emissiveIntensity={1.4} toneMapped={false} />
            </mesh>
            {work && <BayWork work={work} truck={dock?.truck?.code ?? ''} />}
            <StagedPallets dock={id} />
            <Label position={[0, DOCK_DOOR.height + 2.4, 0.5]} visible={!work && (state.hovered || state.selected)}>
                {name}
            </Label>
        </group>
    );
}

/** Delivered pallets set down in the staging area behind the door, waiting for their slot. */
function StagedPallets({ dock }: { dock: string }) {
    const receipts = useWarehouseStore((state) => state.fleet.receipts);
    const count = useMemo(() => stagedAt(receipts).get(dock) ?? 0, [receipts, dock]);
    if (count === 0) return null;

    return (
        <group position={[0, 0, -STAGING_DEPTH]}>
            {Array.from({ length: Math.min(count, 6) }, (_, index) => {
                const x = ((index % 3) - 1) * 1.1;
                const z = -Math.floor(index / 3) * 1.1;
                return (
                    <group key={index} position={[x, 0, z]}>
                        <mesh position={[0, 0.06, 0]}>
                            <boxGeometry args={[1.0, 0.12, 1.0]} />
                            <meshStandardMaterial color={COLORS.pallet} />
                        </mesh>
                        <mesh position={[0, 0.45, 0]} castShadow>
                            <boxGeometry args={[0.9, 0.66, 0.9]} />
                            <meshStandardMaterial color={COLORS.royalLight} />
                        </mesh>
                    </group>
                );
            })}
        </group>
    );
}

/** The door rolls up while a truck is backed in, showing the dark opening behind it. */
function RollUpDoor({ open, state }: { open: boolean; state: InteractionState }) {
    const rolled = 0.45;
    const bottom = 0.6;

    return (
        <group>
            <mesh position={[0, bottom + DOCK_DOOR.height / 2, 0.1]}>
                <boxGeometry args={[DOCK_DOOR.width, DOCK_DOOR.height, 0.02]} />
                <meshStandardMaterial color="#0f172a" />
            </mesh>
            <mesh position={[0, open ? bottom + DOCK_DOOR.height - rolled / 2 : bottom + DOCK_DOOR.height / 2, 0.14]}>
                <boxGeometry args={[DOCK_DOOR.width, open ? rolled : DOCK_DOOR.height, open ? 0.3 : 0.06]} />
                <Mat color={open ? COLORS.royal : COLORS.royalLight} state={state} roughness={0.5} />
            </mesh>
        </group>
    );
}

/** Trailer spans this far out from the facade once the truck is backed into the bay. */
const TRAILER = { from: 1.0, to: 6.8, roof: 3.75 } as const;

/**
 * Above the trailer at the bay, one block per pallet of the visit: solid for pallets aboard,
 * ghosted for those still to load or already unloaded, so the trailer fills or empties in place.
 */
function BayWork({ work, truck }: { work: DockWork; truck: string }) {
    const aboard = palletsAboard(work);
    const step = Math.min(0.9, (TRAILER.to - TRAILER.from) / work.total);
    const start = (TRAILER.from + TRAILER.to) / 2 + ((work.total - 1) * step) / 2;
    const { t } = useI18n();

    return (
        <group>
            {Array.from({ length: work.total }, (_, index) => {
                // Loading fills from the cab end towards the doors; unloading empties from the doors.
                const filled = index < aboard;
                const z = start - index * step;
                return (
                    <group key={index} position={[0, TRAILER.roof + 0.25, z]}>
                        <mesh position={[0, 0, 0]}>
                            <boxGeometry args={[1.0, 0.12, step * 0.85]} />
                            <meshStandardMaterial color={COLORS.pallet} transparent opacity={filled ? 1 : 0.25} />
                        </mesh>
                        <mesh position={[0, 0.36, 0]}>
                            <boxGeometry args={[0.9, 0.6, step * 0.75]} />
                            <meshStandardMaterial
                                color={filled ? COLORS.amber : COLORS.white}
                                transparent
                                opacity={filled ? 1 : 0.35}
                            />
                        </mesh>
                    </group>
                );
            })}
            <Label position={[0, TRAILER.roof + 1.8, (TRAILER.from + TRAILER.to) / 2]} visible>
                {t('dock.bay_work', {
                    operation: `dock.operation.${work.operation}`,
                    truck,
                    done: work.done,
                    total: work.total,
                    forklift: work.forklift,
                })}
            </Label>
        </group>
    );
}

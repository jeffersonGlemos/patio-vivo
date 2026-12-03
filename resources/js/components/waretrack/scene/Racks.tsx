import type { ThreeEvent } from '@react-three/fiber';
import { useLayoutEffect, useMemo, useRef } from 'react';
import { Color, Object3D, type InstancedMesh } from 'three';

import { useSelectedOrder, useSelectedReceipt, useWarehouseStore } from '../../../hooks/useWarehouseStore';
import { useI18n } from '../../../lib/i18n';
import { orderSlots } from '../../../lib/waretrack/orders';
import { receiptSlots } from '../../../lib/waretrack/receipts';
import { matchingSlots } from '../../../lib/waretrack/search';
import type { StorageSlot } from '../../../types/waretrack';
import { Label } from './interaction';
import { CATEGORY_COLORS, COLORS, RACK } from './layout';
import { track } from './registry';

interface Upright {
    x: number;
    z: number;
    height: number;
}

/**
 * Every shelf, upright and load of one warehouse as four instanced meshes, so hundreds of slots
 * cost four draw calls. Slots sit on the floor plan's (x, y), which is the scene's (x, z).
 */
export function Racks({ warehouse }: { warehouse: string }) {
    const locations = useWarehouseStore((state) => state.locations);
    const slots = useMemo(() => locations.filter((slot) => slot.warehouse === warehouse), [locations, warehouse]);
    const uprights = useMemo(() => uprightsFor(slots), [slots]);
    const loaded = useMemo(() => slots.filter((slot) => slot.usedM3 > 0), [slots]);

    useLayoutEffect(() => {
        for (const slot of slots) track({ kind: 'location', id: slot.code }).set(slot.x, slot.z + 0.5, slot.y);
    }, [slots]);

    return (
        <group>
            <Uprights uprights={uprights} />
            <Shelves slots={slots} />
            <Loads slots={loaded} />
            <HitBoxes slots={slots} />
            <HoverLabel slots={slots} />
            <OrderPins slots={slots} />
            <ReceiptPins slots={slots} />
        </group>
    );
}

function uprightsFor(slots: StorageSlot[]): Upright[] {
    const runs = new Map<string, { x: number; bays: Set<number>; top: number }>();

    for (const slot of slots) {
        const key = `${slot.aisle}${slot.side}`;
        const run = runs.get(key) ?? { x: slot.x, bays: new Set<number>(), top: 0 };
        run.bays.add(slot.y);
        run.top = Math.max(run.top, slot.z + RACK.levelHeight);
        runs.set(key, run);
    }

    return [...runs.values()].flatMap((run) => {
        const ys = [...run.bays].sort((a, b) => a - b);
        const edges = [...ys.map((y) => y - RACK.bay / 2), (ys.at(-1) ?? 0) + RACK.bay / 2];

        return edges.flatMap((z) =>
            [-1, 1].map((side) => ({ x: run.x + (side * RACK.depth) / 2, z, height: run.top })),
        );
    });
}

const dummy = new Object3D();

function Uprights({ uprights }: { uprights: Upright[] }) {
    const mesh = useRef<InstancedMesh>(null);

    useLayoutEffect(() => {
        if (!mesh.current) return;
        uprights.forEach((upright, index) => {
            dummy.position.set(upright.x, upright.height / 2, upright.z);
            dummy.scale.set(1, upright.height, 1);
            dummy.updateMatrix();
            mesh.current?.setMatrixAt(index, dummy.matrix);
        });
        mesh.current.instanceMatrix.needsUpdate = true;
    }, [uprights]);

    return (
        <instancedMesh ref={mesh} args={[undefined, undefined, uprights.length]} castShadow raycast={() => null}>
            <boxGeometry args={[0.09, 1, 0.09]} />
            <meshStandardMaterial color={COLORS.royal} roughness={0.6} />
        </instancedMesh>
    );
}

function Shelves({ slots }: { slots: StorageSlot[] }) {
    const mesh = useRef<InstancedMesh>(null);

    useLayoutEffect(() => {
        if (!mesh.current) return;
        slots.forEach((slot, index) => {
            dummy.position.set(slot.x, slot.z - 0.04, slot.y);
            dummy.scale.set(1, 1, 1);
            dummy.updateMatrix();
            mesh.current?.setMatrixAt(index, dummy.matrix);
        });
        mesh.current.instanceMatrix.needsUpdate = true;
    }, [slots]);

    return (
        <instancedMesh ref={mesh} args={[undefined, undefined, slots.length]} receiveShadow raycast={() => null}>
            <boxGeometry args={[RACK.depth, 0.07, RACK.bay - 0.02]} />
            <meshStandardMaterial color={COLORS.amber} roughness={0.7} />
        </instancedMesh>
    );
}

const DIMMED = new Color('#e2e8f0');
const MATCH = new Color(COLORS.royal);
const SELECTED = new Color('#1d4ed8');
const TO_PICK = new Color(COLORS.amber);
const PICKED = new Color('#10b981');
const TO_STORE = new Color(COLORS.royal);

/** Each load's height is the slot's volume fill, coloured by its main product's category. */
function Loads({ slots }: { slots: StorageSlot[] }) {
    const mesh = useRef<InstancedMesh>(null);
    const search = useWarehouseStore((state) => state.search);
    const locations = useWarehouseStore((state) => state.locations);
    const selection = useWarehouseStore((state) => state.selection);
    const hovered = useWarehouseStore((state) => state.hovered);
    const order = useSelectedOrder();
    const picks = useMemo(() => orderSlots(order), [order]);
    const receipt = useSelectedReceipt();
    const putaway = useMemo(() => receiptSlots(receipt), [receipt]);

    useLayoutEffect(() => {
        if (!mesh.current) return;
        slots.forEach((slot, index) => {
            const fill = Math.min(1, slot.usedM3 / slot.capacityM3);
            const height = Math.max(0.08, fill * RACK.clearHeight);
            dummy.position.set(slot.x, slot.z + height / 2, slot.y);
            dummy.scale.set(1, height, 1);
            dummy.updateMatrix();
            mesh.current?.setMatrixAt(index, dummy.matrix);
        });
        mesh.current.instanceMatrix.needsUpdate = true;
    }, [slots]);

    useLayoutEffect(() => {
        if (!mesh.current) return;
        const matches = matchingSlots(locations, search);
        const color = new Color();

        slots.forEach((slot, index) => {
            const category = slot.lines[0]?.category ?? '';
            color.set(CATEGORY_COLORS[category] ?? COLORS.pallet);
            if (matches) color.copy(matches.has(slot.code) ? MATCH : DIMMED);
            if (picks) {
                const picked = picks.get(slot.code);
                color.copy(picked === undefined ? DIMMED : picked ? PICKED : TO_PICK);
            }
            if (putaway) {
                const stored = putaway.get(slot.code);
                color.copy(stored === undefined ? DIMMED : stored ? PICKED : TO_STORE);
            }
            if (hovered?.kind === 'location' && hovered.id === slot.code) color.lerp(new Color('#ffffff'), 0.35);
            if (selection?.kind === 'location' && selection.id === slot.code) color.copy(SELECTED);
            mesh.current?.setColorAt(index, color);
        });
        if (mesh.current.instanceColor) mesh.current.instanceColor.needsUpdate = true;
    }, [slots, locations, search, selection, hovered, picks, putaway]);

    return (
        <instancedMesh ref={mesh} args={[undefined, undefined, slots.length]} castShadow raycast={() => null}>
            <boxGeometry args={[RACK.depth - 0.12, 1, RACK.bay - 0.14]} />
            <meshStandardMaterial roughness={0.75} />
        </instancedMesh>
    );
}

/** Invisible slot-sized boxes that turn pointer hits into slot selections, empty slots included. */
function HitBoxes({ slots }: { slots: StorageSlot[] }) {
    const mesh = useRef<InstancedMesh>(null);

    useLayoutEffect(() => {
        if (!mesh.current) return;
        slots.forEach((slot, index) => {
            dummy.position.set(slot.x, slot.z + RACK.clearHeight / 2, slot.y);
            dummy.scale.set(1, 1, 1);
            dummy.updateMatrix();
            mesh.current?.setMatrixAt(index, dummy.matrix);
        });
        mesh.current.instanceMatrix.needsUpdate = true;
        mesh.current.computeBoundingSphere();
    }, [slots]);

    const slotAt = (event: ThreeEvent<PointerEvent | MouseEvent>) =>
        event.instanceId === undefined ? undefined : slots[event.instanceId];

    return (
        <instancedMesh
            ref={mesh}
            args={[undefined, undefined, slots.length]}
            onPointerMove={(event) => {
                event.stopPropagation();
                const slot = slotAt(event);
                if (!slot) return;
                useWarehouseStore.getState().hover({ kind: 'location', id: slot.code });
                document.body.style.cursor = 'pointer';
            }}
            onPointerOut={() => {
                const { hovered, unhover } = useWarehouseStore.getState();
                if (hovered?.kind === 'location') unhover(hovered);
                document.body.style.cursor = '';
            }}
            onClick={(event) => {
                event.stopPropagation();
                const slot = slotAt(event);
                if (slot) useWarehouseStore.getState().select({ kind: 'location', id: slot.code });
            }}
        >
            <boxGeometry args={[RACK.depth, RACK.clearHeight, RACK.bay]} />
            <meshBasicMaterial transparent opacity={0} depthWrite={false} colorWrite={false} />
        </instancedMesh>
    );
}

function HoverLabel({ slots }: { slots: StorageSlot[] }) {
    const hovered = useWarehouseStore((state) => state.hovered);
    const slot = hovered?.kind === 'location' ? slots.find((s) => s.code === hovered.id) : undefined;
    const { t } = useI18n();
    if (!slot) return null;

    const fill = Math.round((slot.usedM3 / slot.capacityM3) * 100);

    return (
        <Label position={[slot.x, slot.z + RACK.levelHeight + 0.6, slot.y]} visible>
            <span className="font-mono">{slot.code}</span>
            <span className="ml-1.5 text-slate-400">
                {slot.lines[0] ? `${slot.lines[0].name} · ${fill}%` : t('slot.empty')}
            </span>
        </Label>
    );
}

/** A pin above each slot the selected order picks from: amber until the picker has been, then green. */
function OrderPins({ slots }: { slots: StorageSlot[] }) {
    const order = useSelectedOrder();
    const { t } = useI18n();

    // The camera follows an order to the middle of its pick slots.
    const locations = order?.tasks.map((task) => task.location).join(',');
    useLayoutEffect(() => {
        if (!order) return;
        const picks = slots.filter((slot) => order.tasks.some((task) => task.location === slot.code));
        if (picks.length === 0) return;
        const mean = (pick: (slot: StorageSlot) => number) =>
            picks.reduce((sum, slot) => sum + pick(slot), 0) / picks.length;
        track({ kind: 'order', id: order.code }).set(
            mean((slot) => slot.x),
            1,
            mean((slot) => slot.y),
        );
        // eslint-disable-next-line react-hooks/exhaustive-deps -- only a new set of slots moves the focus
    }, [order?.code, locations, slots]);

    if (!order) return null;

    return (
        <group>
            {order.tasks.map((task, index) => {
                const slot = slots.find((s) => s.code === task.location);
                if (!slot) return null;
                const color = task.picked ? '#10b981' : COLORS.amber;
                return (
                    <group
                        key={`${task.location}${task.sku}`}
                        position={[slot.x, slot.z + RACK.levelHeight + 0.5, slot.y]}
                    >
                        <mesh rotation-x={Math.PI}>
                            <coneGeometry args={[0.22, 0.5, 12]} />
                            <meshStandardMaterial color={color} emissive={color} emissiveIntensity={0.5} />
                        </mesh>
                        <mesh position={[0, 0.42, 0]}>
                            <sphereGeometry args={[0.24, 14, 14]} />
                            <meshStandardMaterial color={color} emissive={color} emissiveIntensity={0.5} />
                        </mesh>
                        {index === order.tasks.findIndex((pending) => !pending.picked) && (
                            <Label position={[0, 1.1, 0]} visible>
                                {t('order.next_pick', { quantity: task.quantity, sku: task.sku })}
                            </Label>
                        )}
                    </group>
                );
            })}
        </group>
    );
}

/**
 * A pin above each slot the selected delivery fills: blue until its pallet is set down, then
 * green. The next pallet's pin says what is coming.
 */
function ReceiptPins({ slots }: { slots: StorageSlot[] }) {
    const receipt = useSelectedReceipt();
    const { t } = useI18n();

    const locations = receipt?.pallets.map((pallet) => pallet.location).join(',');
    useLayoutEffect(() => {
        if (!receipt) return;
        const targets = slots.filter((slot) => receipt.pallets.some((pallet) => pallet.location === slot.code));
        if (targets.length === 0) return;
        const mean = (pick: (slot: StorageSlot) => number) =>
            targets.reduce((sum, slot) => sum + pick(slot), 0) / targets.length;
        track({ kind: 'receipt', id: receipt.code }).set(
            mean((slot) => slot.x),
            1,
            mean((slot) => slot.y),
        );
        // eslint-disable-next-line react-hooks/exhaustive-deps -- only a new set of slots moves the focus
    }, [receipt?.code, locations, slots]);

    if (!receipt) return null;
    const next = receipt.pallets.findIndex((pallet) => !pallet.stored);

    return (
        <group>
            {receipt.pallets.map((pallet, index) => {
                const slot = slots.find((s) => s.code === pallet.location);
                if (!slot) return null;
                const color = pallet.stored ? '#10b981' : COLORS.royal;
                return (
                    <group key={pallet.number} position={[slot.x, slot.z + RACK.levelHeight + 0.5, slot.y]}>
                        <mesh rotation-x={Math.PI}>
                            <coneGeometry args={[0.22, 0.5, 12]} />
                            <meshStandardMaterial color={color} emissive={color} emissiveIntensity={0.5} />
                        </mesh>
                        <mesh position={[0, 0.42, 0]}>
                            <boxGeometry args={[0.4, 0.3, 0.4]} />
                            <meshStandardMaterial color={color} emissive={color} emissiveIntensity={0.5} />
                        </mesh>
                        <Label position={[0, 1.1, 0]} visible={index === next}>
                            {t('receipt.next_putaway', {
                                pallet: pallet.number,
                                quantity: pallet.quantity,
                                sku: pallet.sku,
                            })}
                        </Label>
                    </group>
                );
            })}
        </group>
    );
}

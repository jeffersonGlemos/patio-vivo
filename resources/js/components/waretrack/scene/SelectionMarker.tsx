import { useFrame } from '@react-three/fiber';
import { useRef } from 'react';
import type { Group } from 'three';

import { useWarehouseStore } from '../../../hooks/useWarehouseStore';
import { COLORS } from './layout';
import { keyOf, positions } from './registry';

const RADIUS: Record<string, number> = {
    truck: 6,
    dock: 3.2,
    warehouse: 14,
    forklift: 2.2,
    location: 0.9,
    picker: 0.8,
};

/** A pulsing royal-blue ring on the ground under the selected object. */
export function SelectionMarker() {
    const group = useRef<Group>(null);
    const selection = useWarehouseStore((state) => state.selection);

    useFrame(({ clock }) => {
        if (!group.current || !selection) return;
        const position = positions.get(keyOf(selection));
        if (!position) return;

        group.current.position.set(position.x, 0.08, position.z);
        group.current.scale.setScalar(1 + Math.sin(clock.elapsedTime * 3) * 0.06);
    });

    if (!selection) return null;
    const radius = RADIUS[selection.kind] ?? 4;

    return (
        <group ref={group}>
            <mesh rotation-x={-Math.PI / 2}>
                <ringGeometry args={[radius, radius + 0.35, 64]} />
                <meshBasicMaterial color={COLORS.royal} transparent opacity={0.9} />
            </mesh>
            <mesh rotation-x={-Math.PI / 2} position-y={-0.01}>
                <circleGeometry args={[radius, 64]} />
                <meshBasicMaterial color={COLORS.royal} transparent opacity={0.08} />
            </mesh>
        </group>
    );
}

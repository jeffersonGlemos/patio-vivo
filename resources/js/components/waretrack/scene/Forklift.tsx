import { Mat, type InteractionState } from './interaction';
import { COLORS } from './layout';

const POSTS: [number, number][] = [
    [0.55, -0.7],
    [-0.55, -0.7],
    [0.55, 0.35],
    [-0.55, 0.35],
];

/** Compact forklift facing +z with mast, forks and, when working, a pallet on the forks. */
export function ForkliftModel({ state, loaded }: { state: InteractionState; loaded: boolean }) {
    return (
        <group>
            <mesh position={[0, 0.7, -0.2]} castShadow>
                <boxGeometry args={[1.3, 0.9, 1.9]} />
                <Mat color={COLORS.amber} state={state} roughness={0.6} />
            </mesh>
            <mesh position={[0, 0.85, -1.05]} castShadow>
                <boxGeometry args={[1.25, 0.7, 0.4]} />
                <Mat color={COLORS.slate} state={state} />
            </mesh>
            {POSTS.map(([x, z]) => (
                <mesh key={`${x}${z}`} position={[x, 1.75, z]}>
                    <boxGeometry args={[0.08, 1.2, 0.08]} />
                    <Mat color={COLORS.slate} state={state} />
                </mesh>
            ))}
            <mesh position={[0, 2.38, -0.17]} castShadow>
                <boxGeometry args={[1.25, 0.08, 1.2]} />
                <Mat color={COLORS.slate} state={state} />
            </mesh>
            {[0.4, -0.4].map((x) => (
                <mesh key={x} position={[x, 1.3, 0.85]}>
                    <boxGeometry args={[0.12, 2.4, 0.12]} />
                    <Mat color={COLORS.slate} state={state} />
                </mesh>
            ))}
            {[0.3, -0.3].map((x) => (
                <mesh key={x} position={[x, 0.22, 1.45]}>
                    <boxGeometry args={[0.14, 0.07, 1.1]} />
                    <Mat color={COLORS.slate} state={state} />
                </mesh>
            ))}
            {loaded && (
                <mesh position={[0, 0.72, 1.5]} castShadow>
                    <boxGeometry args={[1.1, 0.9, 1.1]} />
                    <Mat color={COLORS.pallet} state={state} />
                </mesh>
            )}
            {[0.6, -0.6].flatMap((x) =>
                [0.45, -0.75].map((z) => (
                    <mesh key={`${x}${z}`} position={[x, 0.28, z]} rotation-z={Math.PI / 2}>
                        <cylinderGeometry args={[0.28, 0.28, 0.24, 12]} />
                        <Mat color={COLORS.tire} state={state} />
                    </mesh>
                )),
            )}
        </group>
    );
}

export function ChargingStation() {
    return (
        <mesh position={[11, 0.9, -23.4]} castShadow>
            <boxGeometry args={[1.4, 1.8, 0.5]} />
            <meshStandardMaterial color={COLORS.white} roughness={0.7} />
        </mesh>
    );
}

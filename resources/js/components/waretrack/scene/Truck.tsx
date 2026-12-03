import { Mat, type InteractionState } from './interaction';
import { COLORS } from './layout';

const WHEELS: [number, number][] = [3.3, -2.4, -3.5].flatMap((z) => [
    [1.15, z],
    [-1.15, z],
]);

/** Low-poly box truck facing +z: royal-blue cab, white trailer. */
/** Box truck facing +z, its centre midway along the trailer. */
export function TruckModel({ state }: { state: InteractionState }) {
    return (
        <group>
            <mesh position={[0, 0.75, 0]} castShadow>
                <boxGeometry args={[2.3, 0.35, 9]} />
                <Mat color={COLORS.slate} state={state} />
            </mesh>
            <mesh position={[0, 2.35, -1.2]} castShadow receiveShadow>
                <boxGeometry args={[2.5, 2.8, 6.6]} />
                <Mat color={COLORS.white} state={state} />
            </mesh>
            <mesh position={[0, 1.3, -1.2]}>
                <boxGeometry args={[2.53, 0.22, 6.6]} />
                <Mat color={COLORS.royal} state={state} roughness={0.6} />
            </mesh>
            <mesh position={[0, 2, 3.35]} castShadow>
                <boxGeometry args={[2.4, 2.3, 2.2]} />
                <Mat color={COLORS.royal} state={state} roughness={0.55} />
            </mesh>
            <mesh position={[0, 3.4, 2.9]} castShadow>
                <boxGeometry args={[2.3, 0.55, 1.2]} />
                <Mat color={COLORS.royalLight} state={state} roughness={0.55} />
            </mesh>
            <mesh position={[0, 2.45, 4.46]}>
                <boxGeometry args={[2.1, 0.85, 0.06]} />
                <Mat color={COLORS.glass} state={state} roughness={0.2} metalness={0.3} />
            </mesh>
            {WHEELS.map(([x, z]) => (
                <mesh key={`${x}${z}`} position={[x, 0.5, z]} rotation-z={Math.PI / 2} castShadow>
                    <cylinderGeometry args={[0.5, 0.5, 0.4, 14]} />
                    <Mat color={COLORS.tire} state={state} />
                </mesh>
            ))}
        </group>
    );
}

import { COLORS, TREES } from './layout';

/** Stylised trees: a thin trunk under one or two faceted canopies. */
export function Trees() {
    return TREES.map(({ position: [x, z], scale }, index) => (
        <group key={`${x}${z}`} position={[x, 0, z]} scale={scale}>
            <mesh position={[0, 0.8, 0]} castShadow>
                <cylinderGeometry args={[0.16, 0.22, 1.6, 6]} />
                <meshStandardMaterial color={COLORS.trunk} roughness={1} />
            </mesh>
            <mesh position={[0, 2.3, 0]} castShadow receiveShadow>
                <icosahedronGeometry args={[1.35, 0]} />
                <meshStandardMaterial color={COLORS.leaves[index % 3]} roughness={0.9} flatShading />
            </mesh>
            {index % 3 === 0 && (
                <mesh position={[0.3, 3.4, 0.1]} castShadow>
                    <icosahedronGeometry args={[0.85, 0]} />
                    <meshStandardMaterial color={COLORS.leaves[(index + 1) % 3]} roughness={0.9} flatShading />
                </mesh>
            )}
        </group>
    ));
}

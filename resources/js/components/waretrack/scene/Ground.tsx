import { CONNECTOR_X, COLORS, DOCKS, HIGHWAY_WIDTH, HIGHWAY_Z, LOOP, ROAD_WIDTH } from './layout';

interface StripProps {
    x: number;
    z: number;
    width: number;
    depth: number;
    y: number;
    color: string;
}

function Strip({ x, z, width, depth, y, color }: StripProps) {
    return (
        <mesh position={[x, y, z]} rotation-x={-Math.PI / 2} receiveShadow>
            <planeGeometry args={[width, depth]} />
            <meshStandardMaterial color={color} roughness={1} />
        </mesh>
    );
}

/** White centre-line dashes along a straight stretch of road. */
function Dashes({ from, to, at, axis }: { from: number; to: number; at: number; axis: 'x' | 'z' }) {
    const dashes: number[] = [];
    for (let position = from + 2; position < to - 2; position += 4) dashes.push(position);

    return dashes.map((position) => (
        <Strip
            key={position}
            x={axis === 'x' ? position : at}
            z={axis === 'x' ? at : position}
            width={axis === 'x' ? 1.8 : 0.22}
            depth={axis === 'x' ? 0.22 : 1.8}
            y={0.05}
            color={COLORS.marking}
        />
    ));
}

export function Ground() {
    const { minX, maxX, minZ, maxZ } = LOOP;
    const loopWidth = maxX - minX + ROAD_WIDTH;
    const loopDepth = maxZ - minZ + ROAD_WIDTH;

    return (
        <group>
            <Strip x={0} z={0} width={400} depth={400} y={0} color={COLORS.ground} />
            <Strip x={0} z={(minZ + maxZ) / 2} width={loopWidth} depth={loopDepth} y={0.01} color={COLORS.pad} />

            {/* Loop road around the site. */}
            <Strip x={0} z={maxZ} width={loopWidth} depth={ROAD_WIDTH} y={0.03} color={COLORS.road} />
            <Strip x={0} z={minZ} width={loopWidth} depth={ROAD_WIDTH} y={0.03} color={COLORS.road} />
            <Strip x={minX} z={(minZ + maxZ) / 2} width={ROAD_WIDTH} depth={loopDepth} y={0.03} color={COLORS.road} />
            <Strip x={maxX} z={(minZ + maxZ) / 2} width={ROAD_WIDTH} depth={loopDepth} y={0.03} color={COLORS.road} />
            <Dashes from={minX} to={maxX} at={maxZ} axis="x" />
            <Dashes from={minX} to={maxX} at={minZ} axis="x" />
            <Dashes from={minZ} to={maxZ} at={minX} axis="z" />
            <Dashes from={minZ} to={maxZ} at={maxX} axis="z" />

            {/* Public highway and the site entrance. */}
            <Strip x={0} z={HIGHWAY_Z} width={400} depth={HIGHWAY_WIDTH} y={0.03} color={COLORS.road} />
            <Dashes from={-140} to={140} at={HIGHWAY_Z} axis="x" />
            <Strip
                x={CONNECTOR_X}
                z={(maxZ + HIGHWAY_Z) / 2}
                width={ROAD_WIDTH}
                depth={HIGHWAY_Z - maxZ}
                y={0.025}
                color={COLORS.road}
            />

            {/* Loading apron in front of the docks, with a bay marking either side of each door. */}
            <Strip x={-1} z={9.5} width={60} depth={17} y={0.02} color={COLORS.apron} />
            {Object.entries(DOCKS).flatMap(([id, dock]) =>
                [-1.9, 1.9].map((offset) => (
                    <Strip
                        key={`${id}${offset}`}
                        x={dock.x + offset}
                        z={dock.z + 5.5}
                        width={0.16}
                        depth={10}
                        y={0.04}
                        color={COLORS.marking}
                    />
                )),
            )}

            <PalletStacks />
        </group>
    );
}

/** Staged pallets in the yard between the two main warehouses. */
function PalletStacks() {
    const stacks: [number, number, number][] = [
        [-4.2, -11, 2],
        [-4.2, -8.4, 1],
        [2.2, -11, 3],
        [2.2, -8.4, 2],
        [2.2, -2.5, 1],
        [-4.2, -2.5, 2],
    ];

    return stacks.map(([x, z, layers]) => (
        <group key={`${x}${z}`} position={[x, 0, z]}>
            <mesh position={[0, 0.12, 0]} castShadow receiveShadow>
                <boxGeometry args={[1.6, 0.24, 1.6]} />
                <meshStandardMaterial color={COLORS.pallet} roughness={1} />
            </mesh>
            <mesh position={[0, 0.24 + (layers * 0.7) / 2, 0]} castShadow receiveShadow>
                <boxGeometry args={[1.45, layers * 0.7, 1.45]} />
                <meshStandardMaterial color={layers === 3 ? COLORS.royalLight : COLORS.white} roughness={0.9} />
            </mesh>
        </group>
    ));
}

import { Canvas } from '@react-three/fiber';

import { CameraRig } from './CameraRig';
import { Fleet } from './Fleet';
import { Ground } from './Ground';
import { SelectionMarker } from './SelectionMarker';
import { Trees } from './Trees';
import { Warehouses } from './Warehouses';

export function WarehouseScene() {
    return (
        <div className="absolute inset-0 isolate">
            <Scene />
        </div>
    );
}

function Scene() {
    return (
        <Canvas shadows="percentage" dpr={[1, 2]} gl={{ antialias: true }}>
            <color attach="background" args={['#eef2f7']} />

            <CameraRig />

            <hemisphereLight args={['#ffffff', '#cbd5e1', 1.1]} />
            <ambientLight intensity={0.35} />
            <directionalLight
                position={[45, 70, 30]}
                intensity={2.1}
                castShadow
                shadow-mapSize={[2048, 2048]}
                shadow-camera-left={-80}
                shadow-camera-right={80}
                shadow-camera-top={80}
                shadow-camera-bottom={-80}
                shadow-camera-near={1}
                shadow-camera-far={220}
                shadow-bias={-0.0004}
                shadow-normalBias={0.06}
                shadow-radius={4}
            />

            <Ground />
            <Warehouses />
            <Fleet />
            <Trees />
            <SelectionMarker />
        </Canvas>
    );
}

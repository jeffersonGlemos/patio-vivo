import { OrbitControls, OrthographicCamera } from '@react-three/drei';
import { useFrame, useThree } from '@react-three/fiber';
import { useEffect, useRef, type ComponentRef } from 'react';
import { MathUtils, Vector3, type OrthographicCamera as OrthographicCameraImpl } from 'three';

import { useWarehouseStore } from '../../../hooks/useWarehouseStore';
import { keyOf, positions } from './registry';

const HOME_POSITION = new Vector3(62, 58, 62);
const HOME_TARGET = new Vector3(0, 0, -2);
const HOME_ZOOM = 10;
const FOCUS_ZOOM: Record<string, number> = { warehouse: 24, location: 44, order: 30 };
const DEFAULT_FOCUS_ZOOM = 26;
const MIN_ZOOM = 5;
const MAX_ZOOM = 70;

interface Goal {
    target: Vector3 | null;
    follow: string | null;
    zoom: number | null;
    rotate: number;
    position: Vector3 | null;
}

/**
 * An isometric orthographic camera that eases towards whatever the HUD asks for: the selected
 * object (following it if it moves), a zoom level, a quarter turn, or the home view. Any drag by
 * the user cancels the easing so the two never fight.
 */
export function CameraRig() {
    const controls = useRef<ComponentRef<typeof OrbitControls>>(null);
    const camera = useThree((state) => state.camera) as OrthographicCameraImpl;
    const goal = useRef<Goal>({ target: null, follow: null, zoom: null, rotate: 0, position: null });
    const selection = useWarehouseStore((state) => state.selection);
    const command = useWarehouseStore((state) => state.camera);

    useEffect(() => {
        if (!selection) return;
        goal.current.follow = keyOf(selection);
        goal.current.zoom = Math.max(camera.zoom, FOCUS_ZOOM[selection.kind] ?? DEFAULT_FOCUS_ZOOM);
        goal.current.position = null;
    }, [selection, camera]);

    useEffect(() => {
        if (!command) return;
        const current = goal.current.zoom ?? camera.zoom;

        switch (command.command) {
            case 'zoomIn':
                goal.current.zoom = MathUtils.clamp(current * 1.35, MIN_ZOOM, MAX_ZOOM);
                break;
            case 'zoomOut':
                goal.current.zoom = MathUtils.clamp(current / 1.35, MIN_ZOOM, MAX_ZOOM);
                break;
            case 'rotate':
                goal.current.rotate += Math.PI / 4;
                break;
            case 'reset':
                goal.current = {
                    target: HOME_TARGET.clone(),
                    follow: null,
                    zoom: HOME_ZOOM,
                    rotate: 0,
                    position: HOME_POSITION.clone(),
                };
                break;
        }
    }, [command, camera]);

    useEffect(() => {
        const orbit = controls.current;
        if (!orbit) return;

        const cancel = () => {
            goal.current = { target: null, follow: null, zoom: null, rotate: 0, position: null };
        };
        orbit.addEventListener('start', cancel);
        return () => orbit.removeEventListener('start', cancel);
    }, []);

    useFrame((_, delta) => {
        const orbit = controls.current;
        if (!orbit) return;

        const ease = 1 - Math.exp(-delta * 4);
        const wanted = goal.current;
        const followed = wanted.follow ? positions.get(wanted.follow) : undefined;
        const target = followed ?? wanted.target;

        if (target) {
            // Slide camera and target together so the viewing angle stays the same.
            const step = target.clone().sub(orbit.target).multiplyScalar(ease);
            orbit.target.add(step);
            camera.position.add(step);
            if (!followed && step.lengthSq() < 1e-5) wanted.target = null;
        }

        if (wanted.position) {
            camera.position.lerp(wanted.position, ease);
            if (camera.position.distanceToSquared(wanted.position) < 1e-3) wanted.position = null;
        }

        if (wanted.rotate !== 0) {
            const step = Math.abs(wanted.rotate) < 0.002 ? wanted.rotate : wanted.rotate * ease;
            camera.position
                .sub(orbit.target)
                .applyAxisAngle(new Vector3(0, 1, 0), step)
                .add(orbit.target);
            wanted.rotate -= step;
        }

        if (wanted.zoom !== null) {
            camera.zoom = MathUtils.lerp(camera.zoom, wanted.zoom, ease);
            camera.updateProjectionMatrix();
            if (Math.abs(camera.zoom - wanted.zoom) < 0.01) wanted.zoom = null;
        }
    });

    return (
        <>
            <OrthographicCamera
                makeDefault
                position={HOME_POSITION.toArray()}
                zoom={HOME_ZOOM}
                near={-500}
                far={1000}
            />
            <OrbitControls
                ref={controls}
                makeDefault
                target={HOME_TARGET.toArray()}
                enableDamping
                dampingFactor={0.08}
                minPolarAngle={0.2}
                maxPolarAngle={Math.PI / 2.35}
                minZoom={MIN_ZOOM}
                maxZoom={MAX_ZOOM}
                screenSpacePanning
            />
        </>
    );
}

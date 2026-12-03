import { Line } from '@react-three/drei';
import { useFrame } from '@react-three/fiber';
import { Pause } from 'lucide-react';
import { useLayoutEffect, useMemo, useRef } from 'react';
import { MathUtils, type Group } from 'three';

import { serverNow, useWarehouseStore } from '../../../hooks/useWarehouseStore';
import { useI18n } from '../../../lib/i18n';
import { pointAt, poseAt } from '../../../lib/waretrack/motion';
import { isPaused, statusOf } from '../../../lib/waretrack/yard';
import type { ActorPlan, ActorState, Route } from '../../../types/waretrack';
import { ChargingStation, ForkliftModel } from './Forklift';
import { useInteraction, Label, Mat, type InteractionState } from './interaction';
import { COLORS } from './layout';
import { track } from './registry';
import { TruckModel } from './Truck';

const LABEL_HEIGHT = { truck: 5, forklift: 3.6, picker: 2.6 } as const;
const TRACK_HEIGHT = { truck: 2, forklift: 1, picker: 1 } as const;

/** Every actor from the fleet plans, posed at 60 fps from its mission and the server's clock. */
export function Fleet() {
    const actors = useWarehouseStore((state) => state.fleet.actors);

    return (
        <>
            {actors.map((actor) => (
                <Actor key={actor.code} actor={actor} />
            ))}
            <SelectedRoute />
            <ChargingStation />
        </>
    );
}

function Actor({ actor }: { actor: ActorPlan }) {
    const group = useRef<Group>(null);
    const { state, handlers } = useInteraction(actor.kind, actor.code);
    const live = useWarehouseStore((store) => store.frame?.actors.find((a) => a.code === actor.code));
    const tracked = useMemo(() => track({ kind: actor.kind, id: actor.code }), [actor.kind, actor.code]);
    const initial = useMemo(() => poseAt(actor, serverNow()), [actor]);
    const i18n = useI18n();
    const paused = isPaused(actor);

    useLayoutEffect(() => {
        if (initial && group.current) {
            group.current.position.set(initial.x, 0, initial.y);
            group.current.rotation.y = initial.heading;
        }
    }, [initial]);

    useFrame((_, delta) => {
        const pose = poseAt(actor, serverNow());
        if (!group.current || !pose) return;

        group.current.position.set(pose.x, 0, pose.y);
        const turn = Math.atan2(
            Math.sin(pose.heading - group.current.rotation.y),
            Math.cos(pose.heading - group.current.rotation.y),
        );
        group.current.rotation.y += turn * MathUtils.clamp(delta * 8, 0, 1);
        tracked.set(pose.x, TRACK_HEIGHT[actor.kind], pose.y);
    });

    if (!initial) return null;

    return (
        <group ref={group} {...handlers}>
            {actor.kind === 'truck' && <TruckModel state={state} />}
            {actor.kind === 'forklift' && (
                <ForkliftModel state={state} loaded={isCarrying(actor.mission?.route, live)} />
            )}
            {actor.kind === 'picker' && <PickerModel state={state} />}
            {/* A paused actor says so where it stands, so the freeze reads on the scene itself. */}
            <Label
                position={[0, LABEL_HEIGHT[actor.kind], 0]}
                visible={paused || state.hovered || state.selected}
                tone={paused ? 'alert' : 'plain'}
            >
                {paused && <Pause className="size-3" />}
                {actor.code} · {live || paused ? statusOf(i18n, actor, live) : actor.name}
            </Label>
        </group>
    );
}

/** A forklift holds a pallet after a pick-up stop and until it drops one off. */
function isCarrying(route: Route | undefined, live: ActorState | undefined): boolean {
    if (!route || !live || live.phase === 'arrived' || live.phase === 'pending') return false;

    const reached = live.phase === 'dwelling' ? (live.stop ?? -1) : (live.stop ?? route.stops.length) - 1;
    let carrying = false;
    for (const stop of route.stops.slice(0, reached + 1)) {
        if (stop.load === 'pick_up') carrying = true;
        if (stop.load === 'drop_off') carrying = false;
    }

    return carrying;
}

/** Low-poly warehouse operator in a hi-vis vest. */
function PickerModel({ state }: { state: InteractionState }) {
    return (
        <group>
            {[0.13, -0.13].map((x) => (
                <mesh key={x} position={[x, 0.42, 0]} castShadow>
                    <boxGeometry args={[0.18, 0.84, 0.22]} />
                    <Mat color={COLORS.slate} state={state} />
                </mesh>
            ))}
            <mesh position={[0, 1.12, 0]} castShadow>
                <boxGeometry args={[0.52, 0.6, 0.3]} />
                <Mat color="#f97316" state={state} />
            </mesh>
            <mesh position={[0, 1.56, 0]} castShadow>
                <sphereGeometry args={[0.16, 12, 12]} />
                <Mat color="#f1c27d" state={state} />
            </mesh>
            <mesh position={[0, 1.7, 0]}>
                <cylinderGeometry args={[0.17, 0.17, 0.08, 12]} />
                <Mat color="#facc15" state={state} />
            </mesh>
        </group>
    );
}

/** The selected actor's route and its stops. */
function SelectedRoute() {
    const actor = useWarehouseStore((state) => {
        const selection = state.selection;
        return selection
            ? state.fleet.actors.find((a) => a.code === selection.id && a.kind === selection.kind)
            : undefined;
    });
    const route = actor?.mission?.route;
    const points = useMemo(() => route?.path.map(([x, y]) => [x, 0.18, y] as [number, number, number]) ?? [], [route]);

    if (!route || points.length < 2) return null;

    return (
        <group>
            <Line
                points={points}
                color={COLORS.royal}
                lineWidth={3}
                transparent
                opacity={0.55}
                dashed
                dashSize={1.2}
                gapSize={0.6}
            />
            {route.stops.map((stop, index) => (
                <StopMarker key={index} route={route} distance={stop.distance} />
            ))}
        </group>
    );
}

function StopMarker({ route, distance }: { route: Route; distance: number }) {
    const [x, y] = useMemo(() => pointAt(route, distance), [route, distance]);

    return (
        <mesh position={[x, 0.2, y]} rotation-x={-Math.PI / 2}>
            <circleGeometry args={[0.45, 20]} />
            <meshBasicMaterial color={COLORS.royal} />
        </mesh>
    );
}

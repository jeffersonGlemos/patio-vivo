/**
 * Mirror of `src/support/motion.rs`: where an actor is along its route at a given moment. Both are
 * checked against `tests/fixtures/motion.json`, so the server and the browser always agree.
 */

import type { ActorPlan, MissionPlan, Motion, Phase, Route } from '../../types/waretrack';

const segmentLength = (a: [number, number], b: [number, number]) => Math.hypot(b[0] - a[0], b[1] - a[1]);

export function routeLength(route: Route): number {
    let length = 0;
    for (let i = 1; i < route.path.length; i++) length += segmentLength(route.path[i - 1]!, route.path[i]!);
    return length;
}

export function routeDuration(route: Route, speed: number): number {
    return routeLength(route) / speed + route.stops.reduce((sum, stop) => sum + stop.dwellS, 0);
}

export function stateAt(route: Route, speed: number, elapsedS: number): Motion {
    const total = routeDuration(route, speed);
    const length = routeLength(route);
    const motion = (distance: number, phase: Phase, stop: number | null, progress: number, remaining: number) =>
        build(route, distance, phase, stop, progress, remaining);

    if (elapsedS < 0) return motion(0, 'pending', route.stops.length > 0 ? 0 : null, 0, total);

    let clock = 0;
    let travelled = 0;

    for (const [index, stop] of route.stops.entries()) {
        const drive = (stop.distance - travelled) / speed;
        if (elapsedS < clock + drive) {
            return motion(travelled + (elapsedS - clock) * speed, 'moving', index, elapsedS / total, total - elapsedS);
        }
        clock += drive;
        travelled = stop.distance;

        if (elapsedS < clock + stop.dwellS) {
            return motion(travelled, 'dwelling', index, elapsedS / total, total - elapsedS);
        }
        clock += stop.dwellS;
    }

    const drive = (length - travelled) / speed;
    if (elapsedS < clock + drive) {
        return motion(travelled + (elapsedS - clock) * speed, 'moving', null, elapsedS / total, total - elapsedS);
    }

    return motion(length, 'arrived', null, 1, 0);
}

function build(
    route: Route,
    distance: number,
    phase: Phase,
    stop: number | null,
    progress: number,
    remaining: number,
): Motion {
    const [x, y, heading] = pointAt(route, distance);
    const reversed = route.reversed.some(([from, to]) => distance > from && distance <= to);

    return {
        x,
        y,
        heading: reversed ? normalize(heading + Math.PI) : heading,
        distance,
        phase,
        stop,
        progress: Math.min(1, Math.max(0, progress)),
        remainingS: Math.max(0, remaining),
    };
}

/** The point at a distance along the path, and the heading of the segment it lies on. */
export function pointAt(route: Route, distance: number): [number, number, number] {
    let walked = 0;
    let heading = 0;

    for (let i = 1; i < route.path.length; i++) {
        const a = route.path[i - 1]!;
        const b = route.path[i]!;
        const length = segmentLength(a, b);
        if (length === 0) continue;
        heading = Math.atan2(b[0] - a[0], b[1] - a[1]);

        if (distance <= walked + length) {
            const t = (distance - walked) / length;
            return [a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t, heading];
        }
        walked += length;
    }

    const last = route.path.at(-1) ?? [0, 0];
    return [last[0], last[1], heading];
}

function normalize(angle: number): number {
    const turn = Math.PI * 2;
    const wrapped = ((angle % turn) + turn) % turn;
    return wrapped > Math.PI ? wrapped - turn : wrapped;
}

/** Mission time elapsed at `nowMs`, frozen while paused or once cancelled; mirrors `MissionPlan::elapsed_s`. */
export function elapsedS(mission: MissionPlan, nowMs: number): number {
    const frozen = [mission.pausedAt, mission.cancelledAt]
        .filter((at): at is string => at !== null)
        .map((at) => Date.parse(at));
    const until = Math.min(nowMs, ...frozen);

    return (until - Date.parse(mission.startedAt) - mission.pausedMs) / 1000;
}

/** Where an actor is at `nowMs`: along its mission, or parked at home without one. */
export function poseAt(actor: ActorPlan, nowMs: number): Motion | null {
    if (actor.mission) return stateAt(actor.mission.route, actor.mission.speedMps, elapsedS(actor.mission, nowMs));
    if (actor.homeX === null || actor.homeY === null) return null;

    return {
        x: actor.homeX,
        y: actor.homeY,
        heading: 0,
        distance: 0,
        phase: 'arrived',
        stop: null,
        progress: 1,
        remainingS: 0,
    };
}

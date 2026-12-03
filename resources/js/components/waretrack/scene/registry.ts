import { Vector3 } from 'three';

import type { Selection } from '../../../types/waretrack';

/**
 * World positions of selectable objects, mutated in place every frame by moving objects. Kept out
 * of React state on purpose: the camera reads it 60 times a second without re-rendering anything.
 */
export const positions = new Map<string, Vector3>();

export const keyOf = (selection: Selection): string => `${selection.kind}:${selection.id}`;

export function track(selection: Selection): Vector3 {
    const key = keyOf(selection);
    let position = positions.get(key);
    if (!position) {
        position = new Vector3();
        positions.set(key, position);
    }
    return position;
}

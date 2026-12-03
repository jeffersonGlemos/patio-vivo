import { useMemo } from 'react';

import { dockStates, type DockState } from '../lib/waretrack/yard';
import { serverNow, useWarehouseStore } from './useWarehouseStore';

/** Every dock and the truck at or bound for it, recomputed with each fleet frame. */
export function useDocks(): DockState[] {
    const site = useWarehouseStore((state) => state.site);
    const actors = useWarehouseStore((state) => state.fleet.actors);
    const frame = useWarehouseStore((state) => state.frame);

    return useMemo(() => dockStates(site, actors, frame, serverNow()), [site, actors, frame]);
}

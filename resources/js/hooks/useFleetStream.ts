import { useEffect } from 'react';

import type { FleetFrame, FleetPlans } from '../types/waretrack';
import { useWarehouseStore } from './useWarehouseStore';

/**
 * Follows the fleet over SSE: plans when they change, and the shared frame every second. The stream
 * never ends on its own; when the server restarts, `EventSource` reconnects and the badge shows it.
 */
export function useFleetStream(): void {
    useEffect(() => {
        const source = new EventSource('/waretrack/fleet');
        const { setFleet, setFrame, setLive } = useWarehouseStore.getState();

        source.onopen = () => setLive('live');
        source.onerror = () => setLive(source.readyState === EventSource.CLOSED ? 'offline' : 'connecting');
        source.addEventListener('plans', (event) => setFleet(JSON.parse(event.data) as FleetPlans));
        source.addEventListener('frame', (event) => setFrame(JSON.parse(event.data) as FleetFrame));

        return () => source.close();
    }, []);
}

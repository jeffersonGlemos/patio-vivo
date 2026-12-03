import { Head } from '@inertiajs/react';
import { useEffect, useState } from 'react';

import { Hud } from '../components/waretrack/hud/Hud';
import { WarehouseScene } from '../components/waretrack/scene/WarehouseScene';
import { useFleetStream } from '../hooks/useFleetStream';
import { usePresence } from '../hooks/usePresence';
import { useWarehouseStore } from '../hooks/useWarehouseStore';
import { usePageI18n } from '../lib/i18n';
import type { FleetFrame, FleetPlans, Site, StorageSlot, Viewer } from '../types/waretrack';

interface Props {
    site: Site;
    locations: StorageSlot[];
    fleet: FleetPlans;
    frame: FleetFrame;
    viewer: Viewer;
}

export default function WareTrack({ site, locations, fleet, frame, viewer }: Props) {
    const { t } = usePageI18n();
    // Seed the store with the server-rendered state before the first paint; the streams take over after.
    useState(() => {
        const store = useWarehouseStore.getState();
        store.setSite(site);
        store.setLocations(locations);
        store.setFleet(fleet);
        store.setFrame(frame);
        store.setMe(viewer);
    });
    // Partial reloads bring fresh stock after orders take units from their slots.
    useEffect(() => useWarehouseStore.getState().setLocations(locations), [locations]);
    useFleetStream();
    usePresence();

    return (
        <>
            <Head title={`${t('app.name')} · ${t('app.tagline')}`} />
            <main className="fixed inset-0 overflow-hidden bg-[#eef2f7] text-slate-800 antialiased select-none">
                <WarehouseScene />
                <Hud />
            </main>
        </>
    );
}

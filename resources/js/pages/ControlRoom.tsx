import { Head, Link, usePoll } from '@inertiajs/react';
import { Boxes, Map as MapIcon } from 'lucide-react';
import { useEffect, useState } from 'react';

import { Brand } from '../components/waretrack/Brand';
import { ActivityLog } from '../components/waretrack/control/ActivityLog';
import { CommandsPanel } from '../components/waretrack/control/CommandsPanel';
import { LiveCharts } from '../components/waretrack/control/LiveCharts';
import { RecordsPanel } from '../components/waretrack/control/RecordsPanel';
import { SimulationPanel } from '../components/waretrack/control/SimulationPanel';
import { Spectators } from '../components/waretrack/control/Spectators';
import { LanguageSwitch } from '../components/waretrack/hud/LanguageSwitch';
import { useActivityFeed, useActivityStore } from '../hooks/useActivityFeed';
import { useFleetStream } from '../hooks/useFleetStream';
import { usePresence } from '../hooks/usePresence';
import { useWarehouseStore } from '../hooks/useWarehouseStore';
import { usePageI18n } from '../lib/i18n';
import type {
    ActivityLine,
    FleetFrame,
    FleetPlans,
    MissionSummary,
    ProductRow,
    Simulation,
    Site,
    StorageSlot,
    Viewer,
} from '../types/waretrack';

interface Props {
    site: Site;
    locations: StorageSlot[];
    fleet: FleetPlans;
    frame: FleetFrame;
    viewer: Viewer;
    simulation: Simulation;
    activities: ActivityLine[];
    missions: MissionSummary[];
    products: ProductRow[];
}

const LIVE_DOT = { live: 'bg-emerald-500', connecting: 'bg-amber-400', offline: 'bg-red-500' } as const;

/**
 * The control room: the same live yard the viewers watch, as data, plus the levers that change it.
 * Open the yard in another window to see each command land in the scene.
 */
export default function ControlRoom({
    site,
    locations,
    fleet,
    frame,
    viewer,
    simulation,
    activities,
    missions,
    products,
}: Props) {
    const { t } = usePageI18n();
    const live = useWarehouseStore((state) => state.live);

    useState(() => {
        const store = useWarehouseStore.getState();
        store.setSite(site);
        store.setLocations(locations);
        store.setFleet(fleet);
        store.setFrame(frame);
        store.setMe(viewer);
        useActivityStore.getState().seed(activities);
    });
    useEffect(() => useWarehouseStore.getState().setLocations(locations), [locations]);
    useFleetStream();
    usePresence();
    useActivityFeed();
    // Missions turn over and stock moves on their own; a light partial reload keeps both current.
    usePoll(4000, { only: ['missions', 'products', 'locations'] });

    return (
        <>
            <Head title={`${t('control.title')} · ${t('app.name')}`} />
            <div className="flex h-screen flex-col bg-slate-100 text-slate-800 antialiased">
                <header className="flex items-center justify-between gap-4 border-b border-slate-200 bg-white px-5 py-3">
                    <div className="flex items-center gap-3">
                        <span className="flex size-9 items-center justify-center rounded-xl bg-blue-600 text-white">
                            <Boxes className="size-5" />
                        </span>
                        <div>
                            <Brand className="block text-[15px] leading-tight" />
                            <p className="text-xs text-slate-500">{t('control.title')}</p>
                        </div>
                    </div>
                    <div className="flex items-center gap-3">
                        <span className="flex items-center gap-1.5 text-xs font-semibold text-slate-600">
                            <span className={`size-2 rounded-full ${LIVE_DOT[live]}`} />
                            {t(`live.${live}`)}
                        </span>
                        <LanguageSwitch />
                        <Link
                            href="/waretrack"
                            className="flex items-center gap-1.5 rounded-lg bg-slate-900 px-3 py-1.5 text-xs font-semibold text-white transition hover:bg-slate-700"
                        >
                            <MapIcon className="size-3.5" />
                            {t('control.open_yard')}
                        </Link>
                    </div>
                </header>

                <main className="grid min-h-0 flex-1 grid-cols-[320px_minmax(0,1fr)_360px] grid-rows-[auto_minmax(0,1fr)] gap-4 p-4">
                    <div className="row-span-2 flex min-h-0 flex-col gap-4 overflow-y-auto">
                        <SimulationPanel simulation={simulation} />
                        <CommandsPanel />
                    </div>
                    <LiveCharts />
                    <div className="row-span-2 flex min-h-0 flex-col gap-4">
                        <Spectators />
                        <div className="min-h-0 flex-1">
                            <ActivityLog />
                        </div>
                    </div>
                    <div className="min-h-0">
                        <RecordsPanel missions={missions} products={products} />
                    </div>
                </main>
            </div>
        </>
    );
}

import { Boxes, Package, Truck } from 'lucide-react';
import { useMemo, type ReactNode } from 'react';

import { useDocks } from '../../../hooks/useDocks';
import { useI18n } from '../../../lib/i18n';
import { useWarehouseStore } from '../../../hooks/useWarehouseStore';
import { liveOf, onSite, stockOf } from '../../../lib/waretrack/yard';
import { Card, ProgressBar } from './ui';

export function KpiCards() {
    const locations = useWarehouseStore((state) => state.locations);
    const actors = useWarehouseStore((state) => state.fleet.actors);
    const frame = useWarehouseStore((state) => state.frame);
    const docks = useDocks();
    const stock = useMemo(() => stockOf(locations), [locations]);
    const { t, number } = useI18n();

    const trucks = actors.filter((actor) => actor.kind === 'truck');
    const inside = trucks.filter((truck) => onSite(liveOf(frame, truck.code))).length;
    const busyDocks = docks.filter((dock) => dock.phase === 'occupied').length;
    const occupancy = stock.capacityM3 > 0 ? (stock.usedM3 / stock.capacityM3) * 100 : 0;

    return (
        <div className="absolute top-[88px] left-4 flex gap-3">
            <Kpi icon={<Package />} label={t('kpi.stock')} value={number(stock.units)} unit={t('kpi.units')}>
                <Note>{t('kpi.skus_in_slots', { skus: number(stock.skus), slots: number(stock.occupied) })}</Note>
            </Kpi>
            <Kpi icon={<Truck />} label={t('kpi.trucks_on_site')} value={String(inside)} unit={`/ ${trucks.length}`}>
                <Note>{t('kpi.docks_busy', { busy: busyDocks, total: docks.length })}</Note>
            </Kpi>
            <Kpi icon={<Boxes />} label={t('kpi.occupancy')} value={number(occupancy)} unit={t('kpi.of_volume')}>
                <ProgressBar value={occupancy} tone={occupancy > 85 ? 'bg-amber-500' : undefined} />
            </Kpi>
        </div>
    );
}

function Kpi({
    icon,
    label,
    value,
    unit,
    children,
}: {
    icon: ReactNode;
    label: string;
    value: string;
    unit: string;
    children: ReactNode;
}) {
    return (
        <Card className="w-52 p-3.5">
            <div className="flex items-center gap-2 text-xs font-medium text-slate-500">
                <span className="flex size-6 items-center justify-center rounded-md bg-blue-50 text-blue-600 [&>svg]:size-3.5">
                    {icon}
                </span>
                {label}
            </div>
            <div className="mt-2 flex items-baseline gap-1">
                <span className="text-2xl font-bold tracking-tight text-slate-900 tabular-nums">{value}</span>
                <span className="text-xs font-medium text-slate-400">{unit}</span>
            </div>
            <div className="mt-1.5">{children}</div>
        </Card>
    );
}

function Note({ children }: { children: ReactNode }) {
    return <p className="truncate text-[11px] font-medium text-slate-400">{children}</p>;
}

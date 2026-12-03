import { Cpu } from 'lucide-react';

import { type I18n, useI18n } from '../../../lib/i18n';
import { useWarehouseStore } from '../../../hooks/useWarehouseStore';
import type { ProcessLoad } from '../../../types/waretrack';

const megabytes = (i18n: I18n, mb: number) =>
    mb >= 1024 ? `${i18n.number(mb / 1024, 1)} GB` : `${i18n.number(mb)} MB`;

/** CPU and memory of the app server, of Reverb and of the host, refreshed with every fleet frame. */
export function SystemMeter() {
    const system = useWarehouseStore((state) => state.frame?.system);
    const i18n = useI18n();
    if (!system) return null;

    return (
        <div className="flex items-center gap-1 rounded-xl bg-slate-50 p-1 ring-1 ring-slate-200/70">
            <Process label="App" load={system.app} cores={system.cores} />
            <Process label="Reverb" load={system.reverb} cores={system.cores} />
            <div
                className="hidden items-center gap-1.5 px-2 text-[11px] text-slate-500 xl:flex"
                title={i18n.t('system.host', {
                    cores: system.cores,
                    used: megabytes(i18n, system.hostMemoryUsedMb),
                    total: megabytes(i18n, system.hostMemoryTotalMb),
                })}
            >
                <Cpu className="size-3.5 text-slate-400" />
                <span className="font-semibold text-slate-700 tabular-nums">{i18n.number(system.hostCpu)}%</span>
                <span className="tabular-nums">
                    {megabytes(i18n, system.hostMemoryUsedMb)}/{megabytes(i18n, system.hostMemoryTotalMb)}
                </span>
            </div>
        </div>
    );
}

function Process({ label, load, cores }: { label: string; load: ProcessLoad | null; cores: number }) {
    const i18n = useI18n();
    if (!load) {
        return (
            <span
                className="rounded-lg px-2 py-1 text-[11px] font-medium text-slate-400"
                title={i18n.t('system.not_running', { process: label })}
            >
                {label} <span className="text-red-500">{i18n.t('system.offline')}</span>
            </span>
        );
    }

    // `cpu` is a share of one core, so a busy multi-threaded process can pass 100%.
    const share = Math.min(100, load.cpu / Math.max(1, cores));
    const tone = share > 60 ? 'bg-red-500' : share > 25 ? 'bg-amber-500' : 'bg-emerald-500';

    return (
        <span
            className="flex items-center gap-1.5 rounded-lg bg-white px-2 py-1 text-[11px] shadow-sm"
            title={i18n.t('system.process', {
                process: label,
                cpu: i18n.number(load.cpu, 1),
                memory: megabytes(i18n, load.memoryMb),
            })}
        >
            <span className="font-semibold text-slate-500">{label}</span>
            <span className="h-3 w-1 overflow-hidden rounded-full bg-slate-200">
                <span className={`block w-full rounded-full ${tone}`} style={{ height: `${Math.max(8, share)}%` }} />
            </span>
            <span className="w-8 font-semibold text-slate-800 tabular-nums">{i18n.number(load.cpu)}%</span>
            <span className="text-slate-400 tabular-nums">{megabytes(i18n, load.memoryMb)}</span>
        </span>
    );
}

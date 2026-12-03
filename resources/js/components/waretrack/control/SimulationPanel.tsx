import { router } from '@inertiajs/react';
import { Gauge } from 'lucide-react';
import type { ReactNode } from 'react';

import { useI18n } from '../../../lib/i18n';
import type { Simulation } from '../../../types/waretrack';
import { Panel, Segmented, Toggle } from './Panel';

const PACES = [0.5, 1, 2, 4];
const INTERVALS = [15, 30, 45, 60, 120];

/** The simulation's settings; each change applies at once and shows in the activity log. */
export function SimulationPanel({ simulation }: { simulation: Simulation }) {
    const { t, number } = useI18n();

    const save = (change: Partial<Simulation>) =>
        router.put(
            '/waretrack/simulation',
            { ...simulation, ...change },
            { preserveScroll: true, preserveState: true },
        );

    return (
        <Panel title={t('control.simulation')} icon={<Gauge />}>
            <div className="space-y-4">
                <Setting title={t('control.autopilot')} hint={t('control.autopilot_hint')}>
                    <Toggle
                        label={t('control.autopilot')}
                        checked={simulation.autopilot}
                        onChange={(autopilot) => save({ autopilot })}
                    />
                </Setting>
                <Segmented
                    label={t('control.autopilot_every')}
                    value={simulation.autopilot_every_s}
                    options={INTERVALS.map((seconds) => ({ value: seconds, label: t('control.every_s', { seconds }) }))}
                    onChange={(autopilot_every_s) => save({ autopilot_every_s })}
                />

                <Setting title={t('control.pace')} hint={t('control.pace_hint')}>
                    <span className="text-sm font-bold text-slate-900 tabular-nums">{number(simulation.pace, 1)}×</span>
                </Setting>
                <Segmented
                    label={t('control.pace')}
                    value={simulation.pace}
                    options={PACES.map((pace) => ({ value: pace, label: `${number(pace, 1)}×` }))}
                    onChange={(pace) => save({ pace })}
                />

                <Setting title={t('control.manual_release')} hint={t('control.manual_release_hint')}>
                    <Toggle
                        label={t('control.manual_release')}
                        checked={simulation.manual_release}
                        onChange={(manual_release) => save({ manual_release })}
                    />
                </Setting>
            </div>
        </Panel>
    );
}

function Setting({ title, hint, children }: { title: string; hint: string; children: ReactNode }) {
    return (
        <div className="flex items-start justify-between gap-4">
            <div>
                <p className="text-sm font-semibold text-slate-800">{title}</p>
                <p className="text-[11px] text-slate-500">{hint}</p>
            </div>
            {children}
        </div>
    );
}

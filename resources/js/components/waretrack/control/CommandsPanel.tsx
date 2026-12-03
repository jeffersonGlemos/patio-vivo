import { useForm } from '@inertiajs/react';
import { Megaphone, Navigation, Send, TerminalSquare, Truck } from 'lucide-react';
import { type FormEvent, type ReactNode, useMemo, useState } from 'react';

import { useWarehouseStore } from '../../../hooks/useWarehouseStore';
import { useI18n } from '../../../lib/i18n';
import { dockName } from '../../../lib/waretrack/yard';
import type { ActorKind } from '../../../types/waretrack';
import { FieldLabel, inputClass, Panel, Segmented } from './Panel';

type Command = 'dock' | 'mission' | 'notice';

const DOCKS = ['D-01', 'D-02', 'D-03', 'D-04', 'D-05', 'D-06'];
const CARGO = [
    'cargo.dry_goods',
    'cargo.beverages',
    'cargo.chilled',
    'cargo.electronics',
    'cargo.packaging',
    'cargo.supplies',
    'cargo.returns',
    'cargo.orders',
];

/**
 * Where each kind of actor may be sent by hand. Bays and dock doors are missing on purpose: a truck
 * only backs into a bay, and a forklift only works a door, during a booked dock visit.
 */
const DESTINATIONS: Record<ActorKind, string[]> = {
    truck: ['HW-W', 'HW-E', 'RD-NW-1', 'RD-NE-1', 'RD-SW-1', 'RD-SE-1', 'RD-CONN'],
    forklift: [
        'CHG',
        'Y-CHG',
        'Y-MID-N',
        'Y-MID-S',
        'D-01-STG',
        'D-02-STG',
        'D-03-STG',
        'D-04-STG',
        'D-05-STG',
        'D-06-STG',
    ],
    picker: ['A-PACK', 'B-PACK', 'C-DOOR', 'A-DOOR', 'B-DOOR', 'A-A01-B01', 'A-A04-B05', 'B-A02-B03', 'B-A04-B01'],
};

const SUBMIT = { preserveScroll: true, preserveState: true } as const;

/** The levers that send someone somewhere: a truck to a dock, any actor on an errand, or a notice to every screen. */
export function CommandsPanel() {
    const { t } = useI18n();
    const [command, setCommand] = useState<Command>('dock');

    return (
        <Panel title={t('control.commands')} icon={<TerminalSquare />}>
            <div className="space-y-4">
                <Segmented
                    label={t('control.commands')}
                    value={command}
                    options={[
                        { value: 'dock', label: t('control.command.dock') },
                        { value: 'mission', label: t('control.command.mission') },
                        { value: 'notice', label: t('control.command.notice') },
                    ]}
                    onChange={setCommand}
                />
                {command === 'dock' && <DockVisitForm />}
                {command === 'mission' && <MissionForm />}
                {command === 'notice' && <NoticeForm />}
            </div>
        </Panel>
    );
}

function DockVisitForm() {
    const i18n = useI18n();
    const { t } = i18n;
    const actors = useWarehouseStore((state) => state.fleet.actors);
    const trucks = useMemo(() => actors.filter((actor) => actor.kind === 'truck'), [actors]);
    const form = useForm({
        truck: trucks[0]?.code ?? 'TRK-101',
        dock: 'D-01',
        operation: 'unloading',
        pallets: 4,
        cargo: CARGO[0],
    });

    const submit = (event: FormEvent) => {
        event.preventDefault();
        form.post('/waretrack/dock-visits', SUBMIT);
    };

    return (
        <form onSubmit={submit} className="space-y-3">
            <div className="grid grid-cols-2 gap-3">
                <FieldLabel label={t('kind.truck')} error={form.errors.truck}>
                    <select
                        className={inputClass}
                        value={form.data.truck}
                        onChange={(event) => form.setData('truck', event.target.value)}
                    >
                        {trucks.map((truck) => (
                            <option key={truck.code} value={truck.code}>
                                {truck.code} · {truck.name}
                            </option>
                        ))}
                    </select>
                </FieldLabel>
                <FieldLabel label={t('kind.dock')} error={form.errors.dock}>
                    <select
                        className={inputClass}
                        value={form.data.dock}
                        onChange={(event) => form.setData('dock', event.target.value)}
                    >
                        {DOCKS.map((dock) => (
                            <option key={dock} value={dock}>
                                {dockName(i18n, dock)}
                            </option>
                        ))}
                    </select>
                </FieldLabel>
            </div>
            <Segmented
                label={t('control.operation')}
                value={form.data.operation}
                options={[
                    { value: 'unloading', label: t('dock.operation.unloading') },
                    { value: 'loading', label: t('dock.operation.loading') },
                ]}
                onChange={(operation) => form.setData('operation', operation)}
            />
            <div className="grid grid-cols-[1fr_2fr] gap-3">
                <FieldLabel label={t('order.pallets')} error={form.errors.pallets}>
                    <input
                        type="number"
                        min={1}
                        max={12}
                        className={inputClass}
                        value={form.data.pallets}
                        onChange={(event) => form.setData('pallets', Number(event.target.value))}
                    />
                </FieldLabel>
                <FieldLabel label={t('control.cargo')} error={form.errors.cargo}>
                    <select
                        className={inputClass}
                        value={form.data.cargo}
                        onChange={(event) => form.setData('cargo', event.target.value)}
                    >
                        {CARGO.map((cargo) => (
                            <option key={cargo} value={cargo}>
                                {t(cargo)}
                            </option>
                        ))}
                    </select>
                </FieldLabel>
            </div>
            <p className="text-[11px] text-slate-500">{t('control.dock_hint')}</p>
            <Submit processing={form.processing} icon={<Truck className="size-4" />} label={t('control.send_truck')} />
        </form>
    );
}

function MissionForm() {
    const { t, number } = useI18n();
    const actors = useWarehouseStore((state) => state.fleet.actors);
    const form = useForm({ actor: actors[0]?.code ?? '', to: DESTINATIONS.truck[0], wait_s: 30 });
    const kind = actors.find((actor) => actor.code === form.data.actor)?.kind ?? 'truck';

    const pick = (code: string) => {
        const next = actors.find((actor) => actor.code === code)?.kind ?? 'truck';
        form.setData({ ...form.data, actor: code, to: DESTINATIONS[next][0] });
    };
    const submit = (event: FormEvent) => {
        event.preventDefault();
        form.post('/waretrack/missions', SUBMIT);
    };

    return (
        <form onSubmit={submit} className="space-y-3">
            <div className="grid grid-cols-2 gap-3">
                <FieldLabel label={t('control.actor')} error={form.errors.actor}>
                    <select
                        className={inputClass}
                        value={form.data.actor}
                        onChange={(event) => pick(event.target.value)}
                    >
                        {actors.map((actor) => (
                            <option key={actor.code} value={actor.code}>
                                {actor.code} · {actor.name}
                            </option>
                        ))}
                    </select>
                </FieldLabel>
                <FieldLabel label={t('control.destination')} error={form.errors.to}>
                    <select
                        className={inputClass}
                        value={form.data.to}
                        onChange={(event) => form.setData('to', event.target.value)}
                    >
                        {DESTINATIONS[kind].map((node) => (
                            <option key={node} value={node}>
                                {node}
                            </option>
                        ))}
                    </select>
                </FieldLabel>
            </div>
            <FieldLabel
                label={t('control.wait_there', { seconds: number(form.data.wait_s) })}
                error={form.errors.wait_s}
            >
                <input
                    type="range"
                    min={5}
                    max={300}
                    step={5}
                    className="w-full accent-blue-600"
                    value={form.data.wait_s}
                    onChange={(event) => form.setData('wait_s', Number(event.target.value))}
                />
            </FieldLabel>
            <p className="text-[11px] text-slate-500">{t('control.mission_hint')}</p>
            <Submit
                processing={form.processing}
                icon={<Navigation className="size-4" />}
                label={t('control.start_mission')}
            />
        </form>
    );
}

function NoticeForm() {
    const { t } = useI18n();
    const form = useForm({ message: '' });

    const submit = (event: FormEvent) => {
        event.preventDefault();
        form.post('/waretrack/notices', { ...SUBMIT, onSuccess: () => form.reset() });
    };

    return (
        <form onSubmit={submit} className="space-y-3">
            <FieldLabel label={t('control.notice_message')} error={form.errors.message}>
                <textarea
                    rows={3}
                    maxLength={160}
                    className={`${inputClass} resize-none`}
                    placeholder={t('control.notice_placeholder')}
                    value={form.data.message}
                    onChange={(event) => form.setData('message', event.target.value)}
                />
            </FieldLabel>
            <p className="text-right text-[11px] text-slate-400 tabular-nums">{form.data.message.length}/160</p>
            <Submit
                processing={form.processing}
                icon={<Megaphone className="size-4" />}
                label={t('control.send_notice')}
            />
        </form>
    );
}

function Submit({ processing, icon, label }: { processing: boolean; icon: ReactNode; label: string }) {
    return (
        <button
            type="submit"
            disabled={processing}
            className="flex w-full items-center justify-center gap-2 rounded-xl bg-blue-600 px-3 py-2 text-sm font-semibold text-white transition hover:bg-blue-700 disabled:opacity-60"
        >
            {processing ? <Send className="size-4 animate-pulse" /> : icon}
            {label}
        </button>
    );
}

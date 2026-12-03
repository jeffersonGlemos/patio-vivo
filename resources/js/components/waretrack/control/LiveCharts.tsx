import { Activity } from 'lucide-react';
import { type PointerEvent, type RefObject, useEffect, useLayoutEffect, useRef, useState } from 'react';

import { useWarehouseStore } from '../../../hooks/useWarehouseStore';
import { useI18n } from '../../../lib/i18n';
import { isOpen } from '../../../lib/waretrack/orders';
import { Panel } from './Panel';

/** One reading per second of server time; frames can arrive faster, so extra ones are skipped. */
interface Sample {
    at: number;
    moving: number;
    openOrders: number;
    appCpu: number;
    reverbCpu: number | null;
}

type Metric = Exclude<keyof Sample, 'at'>;

const WINDOW_MS = 60_000;
const SERIES = '#2563eb';

const CHARTS: { metric: Metric; title: string; unit: string; floor: number }[] = [
    { metric: 'moving', title: 'control.chart.moving', unit: '', floor: 4 },
    { metric: 'openOrders', title: 'control.chart.open_orders', unit: '', floor: 4 },
    { metric: 'appCpu', title: 'control.chart.app_cpu', unit: '%', floor: 10 },
    { metric: 'reverbCpu', title: 'control.chart.reverb_cpu', unit: '%', floor: 10 },
];

/** The last minute of the yard and its servers, one small chart per measure, each on its own scale. */
export function LiveCharts() {
    const { t } = useI18n();
    const samples = useLastMinute();

    return (
        <Panel title={t('control.last_minute')} icon={<Activity />}>
            <div className="grid grid-cols-2 gap-3">
                {CHARTS.map((chart) => (
                    <Sparkline
                        key={chart.metric}
                        title={t(chart.title)}
                        unit={chart.unit}
                        floor={chart.floor}
                        samples={samples}
                        metric={chart.metric}
                    />
                ))}
            </div>
        </Panel>
    );
}

function useLastMinute(): Sample[] {
    const [samples, setSamples] = useState<Sample[]>([]);

    useEffect(
        () =>
            useWarehouseStore.subscribe((state, previous) => {
                const frame = state.frame;
                if (!frame || frame === previous.frame) return;
                const sample: Sample = {
                    at: frame.serverTime,
                    moving: frame.actors.filter((actor) => actor.phase === 'moving').length,
                    openOrders: state.fleet.orders.filter(isOpen).length,
                    appCpu: frame.system.app.cpu,
                    reverbCpu: frame.system.reverb?.cpu ?? null,
                };
                setSamples((kept) => {
                    const last = kept.at(-1);
                    if (last && sample.at - last.at < 1000) return kept;
                    return [...kept, sample].filter((old) => sample.at - old.at <= WINDOW_MS);
                });
            }),
        [],
    );

    return samples;
}

const HEIGHT = 64;
const PAD = { top: 6, right: 8, bottom: 4, left: 2 };

function Sparkline({
    title,
    unit,
    floor,
    samples,
    metric,
}: {
    title: string;
    unit: string;
    floor: number;
    samples: Sample[];
    metric: Metric;
}) {
    const { t, number } = useI18n();
    const box = useRef<HTMLDivElement>(null);
    const width = useWidth(box);
    const [hover, setHover] = useState<number | null>(null);

    const values = samples.map((sample) => sample[metric]);
    const known = values.filter((value): value is number => value !== null);
    const latest = values.at(-1) ?? null;
    const top = niceCeiling(Math.max(floor, ...known));

    const plotWidth = Math.max(1, width - PAD.left - PAD.right);
    const plotHeight = HEIGHT - PAD.top - PAD.bottom;
    // The newest reading sits at the right edge; the minute fills in from there.
    const newest = samples.at(-1)?.at ?? 0;
    const x = (index: number) => PAD.left + plotWidth * (1 - (newest - samples[index].at) / WINDOW_MS);
    const y = (value: number) => PAD.top + plotHeight * (1 - value / top);

    const points = values.flatMap((value, index) => (value === null ? [] : [[x(index), y(value)] as const]));
    const line = points
        .map(([px, py], index) => `${index === 0 ? 'M' : 'L'}${px.toFixed(1)},${py.toFixed(1)}`)
        .join('');
    const area = points.length
        ? `${line}L${points.at(-1)![0].toFixed(1)},${y(0)}L${points[0][0].toFixed(1)},${y(0)}Z`
        : '';

    const onMove = (event: PointerEvent<HTMLDivElement>) => {
        if (samples.length === 0) return;
        const left = event.clientX - event.currentTarget.getBoundingClientRect().left;
        const at = newest - (1 - (left - PAD.left) / plotWidth) * WINDOW_MS;
        let nearest = 0;
        samples.forEach((sample, index) => {
            if (Math.abs(sample.at - at) < Math.abs(samples[nearest].at - at)) nearest = index;
        });
        setHover(nearest);
    };

    const shown = hover === null ? null : values[hover];
    const ago = hover === null ? 0 : Math.round((newest - samples[hover].at) / 1000);
    const format = (value: number | null) => (value === null ? '—' : `${number(value)}${unit}`);

    return (
        <figure className="rounded-xl bg-slate-50 p-3">
            <figcaption className="flex items-baseline justify-between gap-2">
                <span className="truncate text-[11px] font-semibold text-slate-500">{title}</span>
                <span className="text-lg font-bold text-slate-900 tabular-nums">{format(latest)}</span>
            </figcaption>
            <div
                ref={box}
                className="relative mt-1 h-16 cursor-crosshair"
                onPointerMove={onMove}
                onPointerLeave={() => setHover(null)}
            >
                {width > 0 && (
                    <svg width={width} height={HEIGHT} className="block overflow-visible" aria-hidden>
                        <line
                            x1={PAD.left}
                            x2={width - PAD.right}
                            y1={y(top)}
                            y2={y(top)}
                            className="stroke-slate-200"
                        />
                        <line x1={PAD.left} x2={width - PAD.right} y1={y(0)} y2={y(0)} className="stroke-slate-300" />
                        <path d={area} fill={SERIES} fillOpacity={0.1} />
                        <path
                            d={line}
                            fill="none"
                            stroke={SERIES}
                            strokeWidth={2}
                            strokeLinejoin="round"
                            strokeLinecap="round"
                        />
                        {points.length > 0 && (
                            <circle
                                cx={points.at(-1)![0]}
                                cy={points.at(-1)![1]}
                                r={4}
                                fill={SERIES}
                                stroke="#f8fafc"
                                strokeWidth={2}
                            />
                        )}
                        {hover !== null && (
                            <line x1={x(hover)} x2={x(hover)} y1={PAD.top} y2={y(0)} className="stroke-slate-400" />
                        )}
                        {hover !== null && shown !== null && (
                            <circle cx={x(hover)} cy={y(shown)} r={4} fill={SERIES} stroke="#f8fafc" strokeWidth={2} />
                        )}
                    </svg>
                )}
                <span className="pointer-events-none absolute top-0 right-0 text-[10px] text-slate-400 tabular-nums">
                    {format(top)}
                </span>
                {hover !== null && (
                    <div
                        className="pointer-events-none absolute -top-9 z-10 -translate-x-1/2 rounded-lg bg-slate-900 px-2 py-1 text-center whitespace-nowrap text-white shadow-lg"
                        style={{ left: Math.min(Math.max(x(hover), 30), width - 30) }}
                    >
                        <span className="block text-xs font-bold tabular-nums">{format(shown)}</span>
                        <span className="block text-[10px] text-slate-300">
                            {ago === 0 ? t('control.chart.now') : t('control.chart.ago', { seconds: ago })}
                        </span>
                    </div>
                )}
            </div>
            <p className="sr-only">
                {t('control.chart.summary', { title, latest: format(latest), top: format(Math.max(0, ...known)) })}
            </p>
        </figure>
    );
}

/** A round top for the scale: 4, 5, 10, 20, 25, 50, 100… */
function niceCeiling(value: number): number {
    const magnitude = 10 ** Math.floor(Math.log10(Math.max(value, 1)));
    for (const step of [1, 2, 2.5, 5, 10]) {
        if (value <= step * magnitude) return step * magnitude;
    }
    return 10 * magnitude;
}

function useWidth(element: RefObject<HTMLDivElement | null>): number {
    const [width, setWidth] = useState(0);
    useLayoutEffect(() => {
        const node = element.current;
        if (!node) return;
        const observer = new ResizeObserver(([entry]) => setWidth(entry.contentRect.width));
        observer.observe(node);
        return () => observer.disconnect();
    }, [element]);
    return width;
}

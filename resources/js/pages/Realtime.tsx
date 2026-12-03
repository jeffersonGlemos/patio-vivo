import { useConnectionStatus, useEchoPublic } from '@laravel/echo-react';
import { useEffect, useRef, useState, type FormEvent, type ReactNode } from 'react';

import { useI18n, usePageI18n } from '../lib/i18n';

interface Props {
    ticks: number;
}

interface Tick {
    n: number;
    of: number;
}

interface PingPayload {
    message: string;
}

type LogEntry = { at: string; text: string };

const now = (tag: string) => new Date().toLocaleTimeString(tag);

export default function Realtime({ ticks }: Props) {
    const { t } = usePageI18n();

    return (
        <div className="min-h-screen bg-zinc-50 p-8 text-zinc-800">
            <div className="mx-auto max-w-5xl">
                <h1 className="text-2xl font-semibold">{t('realtime.title')}</h1>
                <p className="mt-1 text-sm text-zinc-500">{t('realtime.intro')}</p>

                <div className="mt-8 grid gap-6 md:grid-cols-2">
                    <SsePanel ticks={ticks} />
                    <WebSocketPanel />
                </div>
            </div>
        </div>
    );
}

function SsePanel({ ticks }: { ticks: number }) {
    const [running, setRunning] = useState(false);
    const [progress, setProgress] = useState(0);
    const [log, setLog] = useState<LogEntry[]>([]);
    const source = useRef<EventSource | null>(null);
    const { t, tag } = useI18n();

    const append = (text: string) => setLog((entries) => [{ at: now(tag), text }, ...entries].slice(0, 50));

    const stop = () => {
        source.current?.close();
        source.current = null;
        setRunning(false);
    };

    const start = () => {
        stop();
        setProgress(0);
        setLog([]);
        setRunning(true);

        const stream = new EventSource('/realtime/stream');
        source.current = stream;

        stream.onopen = () => append(t('realtime.opened'));

        stream.addEventListener('tick', (event) => {
            const tick = JSON.parse(event.data) as Tick;
            setProgress(tick.n);
            append(`tick ${tick.n}/${tick.of}`);
        });

        // Laravel ends every stream with an `update` event carrying `</stream>`.
        stream.addEventListener('update', (event) => {
            if (event.data === '</stream>') {
                append(t('realtime.ended'));
                stop();
            }
        });

        stream.onerror = () => {
            append(t('realtime.lost'));
            stop();
        };
    };

    useEffect(() => stop, []);

    return (
        <Panel title="Server-Sent Events" subtitle="GET /realtime/stream">
            <div className="flex items-center gap-3">
                <button
                    onClick={running ? stop : start}
                    className="rounded-md bg-[#F53003] px-4 py-2 text-sm font-medium text-white hover:opacity-90"
                >
                    {t(running ? 'realtime.stop' : 'realtime.start')}
                </button>
                <span className="text-sm tabular-nums text-zinc-500">
                    {progress}/{ticks}
                </span>
            </div>

            <div className="mt-4 h-2 overflow-hidden rounded-full bg-zinc-200">
                <div
                    className="h-full bg-[#F53003] transition-all duration-500"
                    style={{ width: `${(progress / ticks) * 100}%` }}
                />
            </div>

            <Log entries={log} />
        </Panel>
    );
}

function WebSocketPanel() {
    const status = useConnectionStatus();
    const { t, tag } = useI18n();
    const [message, setMessage] = useState(() => t('realtime.greeting'));
    const [log, setLog] = useState<LogEntry[]>([]);
    const [error, setError] = useState<string | null>(null);

    useEchoPublic<PingPayload>('realtime', 'RealtimePing', (payload) => {
        setLog((entries) => [{ at: now(tag), text: payload.message }, ...entries].slice(0, 50));
    });

    const send = async (event: FormEvent) => {
        event.preventDefault();
        setError(null);

        const response = await fetch('/api/realtime/pings', {
            method: 'POST',
            headers: { 'Content-Type': 'application/json', Accept: 'application/json' },
            body: JSON.stringify({ message }),
        });

        if (!response.ok) setError(`HTTP ${response.status}: ${await response.text()}`);
    };

    const color = { connected: 'bg-emerald-500', failed: 'bg-red-500', disconnected: 'bg-red-500' }[status as string];
    const statusLabel = t(`realtime.status.${status}`);

    return (
        <Panel title="WebSocket (Reverb)" subtitle={t('realtime.ws_subtitle')}>
            <div className="flex items-center gap-2 text-sm">
                <span className={`size-2.5 rounded-full ${color ?? 'bg-amber-400'}`} />
                <span className="text-zinc-600">{statusLabel}</span>
            </div>

            <form onSubmit={send} className="mt-4 flex gap-2">
                <input
                    value={message}
                    onChange={(event) => setMessage(event.target.value)}
                    className="min-w-0 flex-1 rounded-md border border-zinc-300 bg-white px-3 py-2 text-sm"
                    maxLength={200}
                />
                <button className="rounded-md bg-zinc-900 px-4 py-2 text-sm font-medium text-white hover:opacity-90">
                    {t('realtime.broadcast')}
                </button>
            </form>
            {error && <p className="mt-2 text-xs break-all text-red-600">{error}</p>}

            <p className="mt-3 text-xs text-zinc-400">{t('realtime.two_tabs')}</p>

            <Log entries={log} />
        </Panel>
    );
}

function Panel({ title, subtitle, children }: { title: string; subtitle: string; children: ReactNode }) {
    return (
        <section className="rounded-xl border border-zinc-200 bg-white p-6 shadow-sm">
            <h2 className="font-semibold">{title}</h2>
            <p className="mb-4 font-mono text-xs text-zinc-400">{subtitle}</p>
            {children}
        </section>
    );
}

function Log({ entries }: { entries: LogEntry[] }) {
    const { t } = useI18n();
    return (
        <ul className="mt-4 h-56 overflow-y-auto rounded-md bg-zinc-950 p-3 font-mono text-xs text-zinc-300">
            {entries.length === 0 && <li className="text-zinc-600">{t('realtime.waiting')}</li>}
            {entries.map((entry, index) => (
                <li key={index}>
                    <span className="text-zinc-500">{entry.at}</span> {entry.text}
                </li>
            ))}
        </ul>
    );
}

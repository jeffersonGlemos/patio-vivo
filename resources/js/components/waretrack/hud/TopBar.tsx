import { useConnectionStatus } from '@laravel/echo-react';
import { Link } from '@inertiajs/react';
import { Boxes, Radio, Search, SlidersHorizontal, X } from 'lucide-react';
import { useMemo, useState } from 'react';

import { useI18n } from '../../../lib/i18n';
import { search } from '../../../lib/waretrack/search';
import { useWarehouseStore } from '../../../hooks/useWarehouseStore';
import type { LiveStatus } from '../../../types/waretrack';
import { Brand } from '../Brand';
import { SystemMeter } from './SystemMeter';
import { LanguageSwitch } from './LanguageSwitch';
import { Card } from './ui';
import { Watchers } from './Watchers';

const LIVE: Record<LiveStatus, { label: string; dot: string; text: string }> = {
    live: { label: 'live.live', dot: 'bg-emerald-500', text: 'text-emerald-700' },
    connecting: { label: 'live.connecting', dot: 'bg-amber-400', text: 'text-amber-700' },
    offline: { label: 'live.offline', dot: 'bg-red-500', text: 'text-red-700' },
};

export function TopBar() {
    const live = useWarehouseStore((state) => state.live);
    const presenterSync = useWarehouseStore((state) => state.presenterSync);
    const togglePresenterSync = useWarehouseStore((state) => state.togglePresenterSync);
    const socket = useConnectionStatus();
    const { label, dot, text } = LIVE[live];
    const { t } = useI18n();

    return (
        <Card className="absolute inset-x-4 top-4 z-20 flex h-14 items-center gap-4 px-4">
            <div className="flex items-center gap-2.5 pr-2">
                <div className="flex size-8 items-center justify-center rounded-lg bg-blue-600 text-white shadow-sm shadow-blue-600/40">
                    <Boxes className="size-4.5" strokeWidth={2.2} />
                </div>
                <Brand className="text-[15px]" />
            </div>

            <SearchBox />

            <div className="ml-auto flex items-center gap-3">
                <SystemMeter />

                <button
                    type="button"
                    onClick={togglePresenterSync}
                    title={t('mirror.hint')}
                    className={`flex items-center gap-1.5 rounded-lg px-2.5 py-1.5 text-xs font-semibold transition ${
                        presenterSync ? 'bg-blue-50 text-blue-700' : 'text-slate-400 hover:bg-slate-100'
                    }`}
                >
                    <Radio className="size-3.5" />
                    {t('mirror.label')}
                    <span
                        className={`size-1.5 rounded-full ${socket === 'connected' ? 'bg-emerald-500' : 'bg-slate-300'}`}
                    />
                </button>

                <span
                    className={`flex items-center gap-1.5 rounded-full bg-white px-2.5 py-1 text-xs font-semibold ring-1 ring-slate-200 ${text}`}
                >
                    <span className="relative flex size-2">
                        {live === 'live' && (
                            <span
                                className={`absolute inline-flex size-full animate-ping rounded-full opacity-75 ${dot}`}
                            />
                        )}
                        <span className={`relative inline-flex size-2 rounded-full ${dot}`} />
                    </span>
                    {t(label)}
                </span>

                <LanguageSwitch />
                <Link
                    href="/waretrack/control"
                    title={t('control.open')}
                    className="flex items-center gap-1.5 rounded-lg bg-slate-900 px-2.5 py-1.5 text-xs font-semibold text-white transition hover:bg-slate-700"
                >
                    <SlidersHorizontal className="size-3.5" />
                    {t('control.short')}
                </Link>
                <Watchers />
            </div>
        </Card>
    );
}

function SearchBox() {
    const query = useWarehouseStore((state) => state.search);
    const setSearch = useWarehouseStore((state) => state.setSearch);
    const select = useWarehouseStore((state) => state.select);
    const site = useWarehouseStore((state) => state.site);
    const locations = useWarehouseStore((state) => state.locations);
    const actors = useWarehouseStore((state) => state.fleet.actors);
    const [focused, setFocused] = useState(false);
    const i18n = useI18n();
    const orders = useWarehouseStore((state) => state.fleet.orders);
    const receipts = useWarehouseStore((state) => state.fleet.receipts);
    const results = useMemo(
        () => search(site, locations, actors, query, orders, i18n, receipts).slice(0, 8),
        [site, locations, actors, query, orders, i18n, receipts],
    );

    return (
        <div className="relative w-full max-w-sm">
            <Search className="pointer-events-none absolute top-1/2 left-3 size-4 -translate-y-1/2 text-slate-400" />
            <input
                value={query}
                onChange={(event) => setSearch(event.target.value)}
                onFocus={() => setFocused(true)}
                onBlur={() => setTimeout(() => setFocused(false), 150)}
                onKeyDown={(event) => {
                    const first = results[0];
                    if (event.key === 'Enter' && first) select(first);
                    if (event.key === 'Escape') setSearch('');
                }}
                placeholder={i18n.t('search.placeholder')}
                className="w-full rounded-xl border border-slate-200 bg-slate-50/80 py-2 pr-8 pl-9 text-sm text-slate-700 outline-none placeholder:text-slate-400 focus:border-blue-500 focus:bg-white"
            />
            {query && (
                <button
                    type="button"
                    aria-label={i18n.t('search.clear')}
                    onClick={() => setSearch('')}
                    className="absolute top-1/2 right-2.5 -translate-y-1/2 text-slate-400 hover:text-slate-600"
                >
                    <X className="size-4" />
                </button>
            )}

            {focused && query.trim() !== '' && (
                <div className="absolute inset-x-0 top-11 overflow-hidden rounded-xl border border-slate-200 bg-white shadow-xl">
                    {results.length === 0 && (
                        <p className="px-3 py-2.5 text-sm text-slate-400">{i18n.t('search.nothing')}</p>
                    )}
                    {results.map((result) => (
                        <button
                            type="button"
                            key={`${result.badge}${result.kind}${result.id}${result.label}`}
                            onMouseDown={() => select(result)}
                            className="flex w-full items-center justify-between gap-3 px-3 py-2 text-left hover:bg-blue-50"
                        >
                            <span className="min-w-0">
                                <span className="block truncate text-sm font-semibold text-slate-800">
                                    {result.label}
                                </span>
                                <span className="block truncate text-xs text-slate-400">{result.detail}</span>
                            </span>
                            <span className="text-[10px] font-semibold tracking-wide text-blue-600 uppercase">
                                {result.badge}
                            </span>
                        </button>
                    ))}
                </div>
            )}
        </div>
    );
}

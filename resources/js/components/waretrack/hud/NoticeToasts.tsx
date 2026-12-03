import { Megaphone, X } from 'lucide-react';
import { useCallback, useState } from 'react';

import { useActivityFeed } from '../../../hooks/useActivityFeed';
import { useI18n } from '../../../lib/i18n';
import type { ActivityLine } from '../../../types/waretrack';

const SHOW_MS = 10_000;

/** Notices sent from the control room, shown for a while on every screen watching the yard. */
export function NoticeToasts() {
    const { t, tx } = useI18n();
    const [notices, setNotices] = useState<ActivityLine[]>([]);

    const dismiss = useCallback((id: number) => setNotices((shown) => shown.filter((line) => line.id !== id)), []);
    const onLine = useCallback(
        (line: ActivityLine) => {
            if (line.kind !== 'notice') return;
            // The channel can hand the same line over twice; one toast per line keeps the keys unique.
            setNotices((shown) => (shown.some((known) => known.id === line.id) ? shown : [line, ...shown].slice(0, 3)));
            window.setTimeout(() => dismiss(line.id), SHOW_MS);
        },
        [dismiss],
    );
    useActivityFeed(onLine);

    if (notices.length === 0) return null;

    return (
        <div className="pointer-events-auto absolute top-[88px] left-1/2 z-10 flex w-[420px] -translate-x-1/2 flex-col gap-2">
            {notices.map((notice) => (
                <div
                    key={notice.id}
                    role="status"
                    className="flex items-start gap-3 rounded-2xl bg-slate-900 px-4 py-3 text-white shadow-xl"
                >
                    <Megaphone className="mt-0.5 size-4 shrink-0 text-amber-300" />
                    <div className="min-w-0 flex-1">
                        <p className="text-[11px] font-semibold tracking-wide text-amber-300 uppercase">
                            {t('notice.from_control')}
                        </p>
                        <p className="text-sm">{tx(notice.message)}</p>
                    </div>
                    <button
                        type="button"
                        aria-label={t('inspector.close')}
                        onClick={() => dismiss(notice.id)}
                        className="rounded p-0.5 text-slate-400 hover:text-white"
                    >
                        <X className="size-4" />
                    </button>
                </div>
            ))}
        </div>
    );
}

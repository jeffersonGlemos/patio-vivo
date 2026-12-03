import { Eye } from 'lucide-react';
import type { ReactNode } from 'react';

import { useWarehouseStore } from '../../../hooks/useWarehouseStore';
import { useI18n } from '../../../lib/i18n';
import { Panel } from './Panel';

/** Who is watching the yard right now and what each of them has selected. */
export function Spectators() {
    const { t } = useI18n();
    const me = useWarehouseStore((state) => state.me);
    const watchers = useWarehouseStore((state) => state.watchers);

    return (
        <Panel
            title={t('control.spectators')}
            icon={<Eye />}
            aside={
                <span className="text-[11px] text-slate-400">
                    {t('presence.online', { count: watchers.length + 1 })}
                </span>
            }
        >
            <ul className="space-y-1.5">
                {me && (
                    <Row color={me.color} name={t('presence.you', { name: t('presence.guest', { name: me.name }) })}>
                        {t('control.here')}
                    </Row>
                )}
                {watchers.map((watcher) => (
                    <Row key={watcher.id} color={watcher.color} name={t('presence.guest', { name: watcher.name })}>
                        {watcher.selection ? (
                            <span className="font-mono">{watcher.selection.id}</span>
                        ) : (
                            t('control.overview')
                        )}
                    </Row>
                ))}
                {watchers.length === 0 && <li className="text-xs text-slate-400">{t('control.nobody_else')}</li>}
            </ul>
        </Panel>
    );
}

function Row({ color, name, children }: { color: string; name: string; children: ReactNode }) {
    return (
        <li className="flex items-center justify-between gap-3 text-xs">
            <span className="flex min-w-0 items-center gap-2">
                <span className="size-2.5 shrink-0 rounded-full" style={{ backgroundColor: color }} />
                <span className="truncate font-medium text-slate-700">{name}</span>
            </span>
            <span className="shrink-0 text-slate-500">{children}</span>
        </li>
    );
}

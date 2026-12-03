import { useI18n } from '../../../lib/i18n';
import { useWarehouseStore } from '../../../hooks/useWarehouseStore';
import type { Viewer, Watcher } from '../../../types/waretrack';

const initial = (viewer: Viewer) => viewer.name.slice(0, 2).toUpperCase();

/** Everyone on the presence channel: this screen first, then the others with what they're looking at. */
export function Watchers() {
    const me = useWarehouseStore((state) => state.me);
    const watchers = useWarehouseStore((state) => state.watchers);
    const select = useWarehouseStore((state) => state.select);
    const { t } = useI18n();
    if (!me) return null;

    const guest = (viewer: Viewer) => t('presence.guest', { name: viewer.name });

    const watching = (watcher: Watcher) =>
        watcher.selection
            ? t('presence.watching', { name: guest(watcher), target: watcher.selection.id })
            : t('presence.overview', { name: guest(watcher) });

    return (
        <div className="flex items-center gap-2">
            <div className="flex -space-x-2">
                <Avatar viewer={me} title={t('presence.you', { name: guest(me) })} />
                {watchers.slice(0, 4).map((watcher) => (
                    <Avatar
                        key={watcher.id}
                        viewer={watcher}
                        title={watching(watcher)}
                        onClick={watcher.selection ? () => select(watcher.selection) : undefined}
                    />
                ))}
                {watchers.length > 4 && (
                    <span className="flex size-8 items-center justify-center rounded-full bg-slate-200 text-[11px] font-bold text-slate-600 ring-2 ring-white">
                        +{watchers.length - 4}
                    </span>
                )}
            </div>
            <span className="hidden text-[11px] font-medium text-slate-500 lg:block">
                {t('presence.online', { count: watchers.length + 1 })}
            </span>
        </div>
    );
}

function Avatar({ viewer, title, onClick }: { viewer: Viewer; title: string; onClick?: () => void }) {
    return (
        <button
            type="button"
            title={title}
            onClick={onClick}
            disabled={!onClick}
            style={{ backgroundColor: viewer.color }}
            className="flex size-8 items-center justify-center rounded-full text-[11px] font-bold text-white ring-2 ring-white transition enabled:hover:z-10 enabled:hover:scale-110"
        >
            {initial(viewer)}
        </button>
    );
}

import { DoorOpen } from 'lucide-react';
import { useEffect } from 'react';

import { useI18n } from '../../../lib/i18n';
import { warehouseName } from '../../../lib/waretrack/yard';
import { useInterior, useWarehouseStore } from '../../../hooks/useWarehouseStore';
import { Card } from './ui';

/** Shown while a warehouse is open in x-ray mode; Esc or the button steps back out to the yard. */
export function InteriorBanner() {
    const interior = useInterior();
    const i18n = useI18n();
    const fallback = useWarehouseStore((state) => state.site.warehouses.find((w) => w.code === interior)?.name);
    const select = useWarehouseStore((state) => state.select);

    useEffect(() => {
        if (!interior) return;
        const onKey = (event: KeyboardEvent) => {
            if (event.key === 'Escape' && !(event.target instanceof HTMLInputElement)) select(null);
        };
        window.addEventListener('keydown', onKey);
        return () => window.removeEventListener('keydown', onKey);
    }, [interior, select]);

    if (!interior) return null;

    return (
        <Card className="absolute top-[88px] left-1/2 flex -translate-x-1/2 items-center gap-3 py-1.5 pr-1.5 pl-4">
            <span className="text-xs text-slate-500">
                {i18n.t('interior.inside')}{' '}
                <strong className="font-semibold text-slate-900">{warehouseName(i18n, interior, fallback)}</strong>
            </span>
            <button
                type="button"
                onClick={() => select(null)}
                className="flex items-center gap-1.5 rounded-xl bg-blue-600 px-3 py-1.5 text-xs font-semibold text-white transition hover:bg-blue-700"
            >
                <DoorOpen className="size-3.5" />
                {i18n.t('interior.leave')}
                <kbd className="rounded bg-white/20 px-1 text-[10px]">Esc</kbd>
            </button>
        </Card>
    );
}

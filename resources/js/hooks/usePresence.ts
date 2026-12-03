import { useEchoPresence } from '@laravel/echo-react';
import { useEffect } from 'react';

import { bindWhisperer, parseSelection, publishSelection, type SelectionWhisper } from '../lib/waretrack/sync';
import type { Viewer } from '../types/waretrack';
import { useWarehouseStore } from './useWarehouseStore';

/**
 * Joins the yard's presence channel: tracks who else is watching, whispers this screen's selection
 * to them and, while presenter sync is on, follows theirs. Whispers go browser to browser through
 * Reverb, so the app server never sees them.
 */
export function usePresence(): void {
    const { channel } = useEchoPresence('waretrack');

    useEffect(() => {
        const presence = channel();
        const store = useWarehouseStore.getState();
        if (!presence) return;

        bindWhisperer(presence, store.me?.id);
        presence
            .here((viewers: Viewer[]) => {
                useWarehouseStore.getState().setWatchers(viewers);
                publishSelection(useWarehouseStore.getState().selection, { follow: false });
            })
            .joining((viewer: Viewer) => {
                useWarehouseStore.getState().addWatcher(viewer);
                // Newcomers only hear about selections made after they join, so announce ours.
                publishSelection(useWarehouseStore.getState().selection, { follow: false });
            })
            .leaving((viewer: Viewer) => useWarehouseStore.getState().removeWatcher(viewer))
            .listenForWhisper('selection', (whisper: SelectionWhisper) => {
                const { presenterSync, select, watch } = useWarehouseStore.getState();
                const selection = parseSelection(whisper);
                watch(whisper.viewer, selection);
                if (presenterSync && whisper.follow) select(selection, { remote: true });
            });

        return () => bindWhisperer(null);
    }, [channel]);
}

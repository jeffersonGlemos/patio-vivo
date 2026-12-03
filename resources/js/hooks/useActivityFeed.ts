import { useEchoPresence } from '@laravel/echo-react';
import { create } from 'zustand';

import type { ActivityLine } from '../types/waretrack';

const KEEP = 120;

interface ActivityState {
    lines: ActivityLine[];
    seed: (lines: ActivityLine[]) => void;
    push: (line: ActivityLine) => void;
}

export const useActivityStore = create<ActivityState>()((set) => ({
    lines: [],
    seed: (lines) => set({ lines }),
    push: (line) =>
        set((state) =>
            state.lines.some((known) => known.id === line.id)
                ? state
                : { lines: [line, ...state.lines].slice(0, KEEP) },
        ),
}));

/**
 * Follows the activity log as the server writes it. It rides the yard's presence channel, which
 * every screen has joined already, so no extra subscription is needed.
 */
export function useActivityFeed(onLine?: (line: ActivityLine) => void): void {
    useEchoPresence<ActivityLine>(
        'waretrack',
        '.activity.logged',
        (line) => {
            useActivityStore.getState().push(line);
            onLine?.(line);
        },
        [onLine],
    );
}

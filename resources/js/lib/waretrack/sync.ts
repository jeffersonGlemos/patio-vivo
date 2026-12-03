import type { Selection, SelectionKind } from '../../types/waretrack';

/** What a browser whispers to the others on the presence channel when its selection changes. */
export interface SelectionWhisper {
    viewer: string;
    kind: SelectionKind | 'none';
    id: string | null;
    /** Whether presenter-synced screens should switch to it, or only show it on the avatar. */
    follow: boolean;
}

interface Whisperer {
    whisper(event: string, data: Record<string, unknown>): unknown;
}

const kinds: readonly string[] = [
    'truck',
    'dock',
    'warehouse',
    'forklift',
    'location',
    'picker',
] satisfies SelectionKind[];

let channel: { whisperer: Whisperer; viewer: string } | null = null;

/** Points selection whispers at the joined presence channel, or stops them with `null`. */
export function bindWhisperer(whisperer: Whisperer | null, viewer = ''): void {
    channel = whisperer ? { whisperer, viewer } : null;
}

/** Tells the other screens what this one has selected, straight through Reverb. */
export function publishSelection(selection: Selection | null, { follow }: { follow: boolean }): void {
    if (!channel) return;

    const whisper: SelectionWhisper = {
        viewer: channel.viewer,
        kind: selection?.kind ?? 'none',
        id: selection?.id ?? null,
        follow,
    };
    channel.whisperer.whisper('selection', { ...whisper });
}

export function parseSelection(whisper: Pick<SelectionWhisper, 'kind' | 'id'>): Selection | null {
    if (whisper.id === null || !kinds.includes(whisper.kind)) return null;

    return { kind: whisper.kind as SelectionKind, id: whisper.id };
}

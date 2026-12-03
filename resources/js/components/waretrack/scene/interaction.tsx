import { Html } from '@react-three/drei';
import type { ThreeEvent } from '@react-three/fiber';
import { useMemo, type ReactNode } from 'react';

import { matchesSearch } from '../../../lib/waretrack/search';
import { useWarehouseStore } from '../../../hooks/useWarehouseStore';
import type { SelectionKind } from '../../../types/waretrack';
import { COLORS } from './layout';

export interface InteractionState {
    hovered: boolean;
    selected: boolean;
    dimmed: boolean;
}

/** Hover, click and search-dimming for one selectable object in the scene. */
export function useInteraction(kind: SelectionKind, id: string) {
    const hovered = useWarehouseStore((state) => state.hovered?.kind === kind && state.hovered.id === id);
    const selected = useWarehouseStore((state) => state.selection?.kind === kind && state.selection.id === id);
    const dimmed = useWarehouseStore(
        (state) => !matchesSearch(state.site, state.locations, state.fleet.actors, kind, id, state.search),
    );

    const handlers = useMemo(() => {
        const { hover, unhover, select } = useWarehouseStore.getState();

        return {
            onPointerOver: (event: ThreeEvent<PointerEvent>) => {
                event.stopPropagation();
                hover({ kind, id });
                document.body.style.cursor = 'pointer';
            },
            onPointerOut: () => {
                unhover({ kind, id });
                document.body.style.cursor = '';
            },
            onClick: (event: ThreeEvent<MouseEvent>) => {
                event.stopPropagation();
                select({ kind, id });
            },
        };
    }, [kind, id]);

    const state: InteractionState = { hovered, selected, dimmed };

    return { state, handlers };
}

interface MatProps {
    color: string;
    state?: InteractionState;
    roughness?: number;
    metalness?: number;
    flatShading?: boolean;
}

/** A standard material that glows royal blue on hover and selection, and fades when filtered out. */
export function Mat({ color, state, roughness = 0.85, metalness = 0, flatShading = false }: MatProps) {
    const glow = state?.selected ? 0.32 : state?.hovered ? 0.18 : 0;

    return (
        <meshStandardMaterial
            color={color}
            emissive={COLORS.royal}
            emissiveIntensity={glow}
            roughness={roughness}
            metalness={metalness}
            flatShading={flatShading}
            transparent
            opacity={state?.dimmed ? 0.16 : 1}
        />
    );
}

interface LabelProps {
    position: [number, number, number];
    visible: boolean;
    /** `alert` marks a state worth seeing without hovering, such as a pause. */
    tone?: 'plain' | 'alert';
    children: ReactNode;
}

const LABEL_TONE = {
    plain: 'border-white/70 bg-white/90 text-slate-700',
    alert: 'border-amber-300 bg-amber-50/95 text-amber-800',
};

/**
 * A floating tag above an object, shown on hover or selection. It stays mounted while hidden:
 * every drei `<Html>` is a React root of its own, and mounting and unmounting one on each hover
 * or pause intermittently fails its cleanup's `removeChild`.
 */
export function Label({ position, visible, tone = 'plain', children }: LabelProps) {
    return (
        <Html position={position} center zIndexRange={[20, 0]} style={{ pointerEvents: 'none' }}>
            <div
                className={`${visible ? 'flex' : 'hidden'} items-center gap-1 rounded-full border px-2.5 py-1 text-[11px] font-semibold whitespace-nowrap shadow-md backdrop-blur ${LABEL_TONE[tone]}`}
            >
                {children}
            </div>
        </Html>
    );
}

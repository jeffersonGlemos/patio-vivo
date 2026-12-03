import { describe, expect, it } from 'vite-plus/test';

import fixture from '../../../../tests/fixtures/motion.json';
import type { Motion, Route } from '../../types/waretrack';
import { stateAt } from './motion';

describe('stateAt', () => {
    it('derives the same states as the shared fixture', () => {
        for (const sample of fixture.samples) {
            const actual = stateAt(fixture.route as Route, fixture.speed, sample.t);
            const expected = sample.expect as Motion;

            for (const key of ['x', 'y', 'heading', 'distance', 'progress', 'remainingS'] as const) {
                expect(actual[key], `t = ${sample.t}, ${key}`).toBeCloseTo(expected[key], 9);
            }
            expect(actual.phase, `t = ${sample.t}`).toBe(expected.phase);
            expect(actual.stop, `t = ${sample.t}`).toBe(expected.stop);
        }
    });
});

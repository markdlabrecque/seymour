import { describe, expect, it } from 'vite-plus/test';

import { failureReason } from './saveFailure';

// Issue #83: a failed save says "Not saved" with the reason: no connection, 401, 413 and 5xx.
describe('failureReason', () => {
    it.each([
        [null, 'The server could not be reached. Check your connection, then try again.'],
        [413, 'It is too large to send. Shorten it, then try again.'],
        [500, 'The server had a problem (500). Try again.'],
        [503, 'The server had a problem (503). Try again.'],
        [404, 'It is no longer on the server.'],
        [429, 'The server refused it (429).'],
    ])('explains status %j', (status, message) => {
        expect(failureReason(status)).toEqual({ signedOut: false, message });
    });

    it.each([
        [401, {}],
        [403, { 'x-csrf-error': 'token-mismatch' }],
    ])('takes status %i with headers %j as signed out', (status, headers) => {
        expect(failureReason(status, headers)).toEqual({ signedOut: true });
    });

    it('does not take a refusal for another cause as signed out', () => {
        expect(failureReason(403, {})).toEqual({ signedOut: false, message: 'The server refused it (403).' });
    });
});

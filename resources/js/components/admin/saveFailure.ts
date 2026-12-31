import { useState } from 'react';

/** Why a write did not reach the server, in the editor's words. */
export type FailureReason = { signedOut: true } | { signedOut: false; message: string };

export interface Failure {
    /** What did not happen, such as `Not saved`. */
    label: string;
    /** The button to press again. */
    retry: string;
    reason: FailureReason;
}

/** `status` is `null` when no answer came back at all. */
export function failureReason(status: number | null, headers: Record<string, unknown> = {}): FailureReason {
    // A token mismatch is a 403: over plain HTTP, a form left past its session gets that before any 401.
    if (status === 401 || (status === 403 && headers['x-csrf-error'] !== undefined)) return { signedOut: true };

    let message = `The server refused it (${status}).`;
    if (status === null) message = 'The server could not be reached. Check your connection, then try again.';
    else if (status === 404) message = 'It is no longer on the server.';
    else if (status === 413) message = 'It is too large to send. Shorten it, then try again.';
    else if (status >= 500) message = `The server had a problem (${status}). Try again.`;

    return { signedOut: false, message };
}

/** Holds the last failed write, and gives the visit options that record one instead of leaving the page. */
export function useSaveFailure() {
    const [failure, setFailure] = useState<Failure | null>(null);

    function visitOptions(label: string, retry: string) {
        const fail = (reason: FailureReason) => setFailure({ label, retry, reason });

        return {
            // Cleared first, so that the same message is announced again when the next try fails too.
            onStart: () => setFailure(null),
            // Returning false stops Inertia from putting the error page where the form is.
            onHttpException: (response: { status: number; headers: Record<string, unknown> }) => {
                fail(failureReason(response.status, response.headers));
                return false;
            },
            onNetworkError: () => {
                fail(failureReason(null));
                return false;
            },
        };
    }

    return { failure, visitOptions };
}

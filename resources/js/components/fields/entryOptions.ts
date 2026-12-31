import type { PublicationStatus } from './schema';

/** An entry as `entry_options` lists it, for the reference widget and the editor's link box. */
export interface EntryOption {
    id: number;
    title: string;
    kind: string;
    status: PublicationStatus | null;
    url: string | null;
}

export const SEARCH_DELAY_MS = 200;

export async function fetchOptions(
    url: string,
    query: Record<string, string>,
    signal: AbortSignal,
): Promise<EntryOption[]> {
    const response = await fetch(`${url}?${new URLSearchParams(query)}`, {
        headers: { Accept: 'application/json' },
        signal,
    });
    if (!response.ok) throw new Error(`Options request failed with ${response.status}`);

    return (await response.json()) as EntryOption[];
}

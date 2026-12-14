import { useEffect, useState, type KeyboardEvent } from 'react';

import FieldError, { errorId } from './FieldError';
import { inputClass, type WidgetProps } from './types';

interface Option {
    id: number;
    title: string;
}

const SEARCH_DELAY_MS = 200;

async function fetchOptions(url: string, query: Record<string, string>, signal: AbortSignal): Promise<Option[]> {
    const response = await fetch(`${url}?${new URLSearchParams(query)}`, {
        headers: { Accept: 'application/json' },
        signal,
    });
    if (!response.ok) throw new Error(`Options request failed with ${response.status}`);

    return (await response.json()) as Option[];
}

/** A combobox that searches the target type's entries and stores the picked one's id. */
export default function ReferenceWidget({ schema, value, onChange, error }: WidgetProps<'reference'>) {
    const { name, label, config } = schema;
    const selectedId = typeof value === 'number' ? value : null;

    const [known, setKnown] = useState<Option | null>(null);
    // What the editor is typing; `null` shows the picked entry's title instead.
    const [search, setSearch] = useState<string | null>(null);
    const [open, setOpen] = useState(false);
    const [options, setOptions] = useState<Option[] | null>(null);
    const [active, setActive] = useState(0);
    const [failed, setFailed] = useState(false);

    const selected = known?.id === selectedId ? known : null;

    // A stored id arrives without its title.
    useEffect(() => {
        if (selectedId === null || selected) return;
        const controller = new AbortController();
        fetchOptions(config.optionsUrl, { id: String(selectedId) }, controller.signal)
            .then(([option]) => setKnown(option ?? null))
            .catch(() => !controller.signal.aborted && setFailed(true));
        return () => controller.abort();
    }, [config.optionsUrl, selectedId, selected]);

    useEffect(() => {
        if (!open) return;
        const controller = new AbortController();
        const timer = setTimeout(() => {
            fetchOptions(config.optionsUrl, { q: search ?? '' }, controller.signal)
                .then((found) => {
                    setOptions(found.filter((option) => option.id !== config.excludedId));
                    setActive(0);
                    setFailed(false);
                })
                .catch(() => !controller.signal.aborted && setFailed(true));
        }, SEARCH_DELAY_MS);
        return () => {
            clearTimeout(timer);
            controller.abort();
        };
    }, [config.optionsUrl, config.excludedId, open, search]);

    const activeId = open && options?.[active] ? `${name}-option-${options[active].id}` : undefined;

    // Focus stays on the input, so the list doesn't scroll to the highlighted option by itself.
    useEffect(() => {
        if (activeId) document.getElementById(activeId)?.scrollIntoView({ block: 'nearest' });
    }, [activeId]);

    function close() {
        setOpen(false);
        setSearch(null);
        setOptions(null);
    }

    function pick(option: Option) {
        setKnown(option);
        onChange(option.id);
        close();
    }

    function onKeyDown(event: KeyboardEvent<HTMLInputElement>) {
        const count = options?.length ?? 0;

        if (event.key === 'ArrowDown' || event.key === 'ArrowUp') {
            event.preventDefault();
            if (!open) setOpen(true);
            else if (count > 0) setActive((active + (event.key === 'ArrowDown' ? 1 : count - 1)) % count);
        } else if (event.key === 'Enter' && open) {
            // Otherwise Enter would submit the whole form.
            event.preventDefault();
            const option = options?.[active];
            if (option) pick(option);
        } else if (event.key === 'Escape' && open) {
            event.preventDefault();
            close();
        }
    }

    const listId = `${name}-options`;
    const hintId = `${name}-hint`;
    const shown = search ?? (selectedId === null ? '' : (selected?.title ?? `Entry ${selectedId}`));

    return (
        <div>
            <label htmlFor={name} className="block text-sm font-medium">
                {label}
            </label>
            <div className="mt-1 flex gap-2">
                <div className="relative min-w-0 grow">
                    <input
                        id={name}
                        type="text"
                        role="combobox"
                        aria-expanded={open}
                        aria-controls={listId}
                        aria-autocomplete="list"
                        aria-activedescendant={activeId}
                        aria-invalid={error ? true : undefined}
                        aria-describedby={[error ? errorId(name) : '', hintId].join(' ').trim()}
                        autoComplete="off"
                        placeholder="Search by title"
                        value={shown}
                        onChange={(event) => {
                            setSearch(event.target.value);
                            setOpen(true);
                        }}
                        onClick={() => setOpen(true)}
                        onBlur={close}
                        onKeyDown={onKeyDown}
                        className={inputClass}
                    />
                    <div
                        id={listId}
                        // A native select or datalist can't show matches fetched as the editor types.
                        // oxlint-disable-next-line jsx-a11y/prefer-tag-over-role
                        role="listbox"
                        tabIndex={-1}
                        aria-label={label}
                        hidden={!open || !options?.length}
                        // Keeps focus in the input, whose blur would close the list before a click or scroll.
                        onMouseDown={(event) => event.preventDefault()}
                        className="absolute z-10 mt-1 max-h-60 w-full overflow-auto rounded-md border border-zinc-300 bg-white py-1 shadow-lg"
                    >
                        {options?.map((option, index) => (
                            // The input keeps focus and handles the keys for every option.
                            // oxlint-disable-next-line jsx-a11y/click-events-have-key-events
                            <div
                                key={option.id}
                                id={`${name}-option-${option.id}`}
                                // An `<option>` only works inside a select or datalist.
                                // oxlint-disable-next-line jsx-a11y/prefer-tag-over-role
                                role="option"
                                tabIndex={-1}
                                aria-selected={option.id === selectedId}
                                onMouseEnter={() => setActive(index)}
                                onClick={() => pick(option)}
                                className={`cursor-pointer px-3 py-2 ${index === active ? 'bg-zinc-100' : ''} ${option.id === selectedId ? 'font-medium' : ''}`}
                            >
                                {option.title}
                            </div>
                        ))}
                    </div>
                </div>
                {selectedId !== null && (
                    <button
                        type="button"
                        onClick={() => {
                            onChange(null);
                            close();
                        }}
                        aria-label={`Clear ${label.toLowerCase()}`}
                        className="shrink-0 rounded-md border border-zinc-300 bg-white px-3 text-sm font-medium hover:bg-zinc-100 focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-zinc-900"
                    >
                        Clear
                    </button>
                )}
            </div>
            <output id={hintId} className="mt-1 block text-sm text-zinc-500">
                {failed
                    ? 'The list could not be loaded. Reload the page and try again.'
                    : open && options?.length === 0
                      ? 'No matches.'
                      : 'Visitors see the link only while the chosen entry is published.'}
            </output>
            <FieldError name={name} error={error} />
        </div>
    );
}

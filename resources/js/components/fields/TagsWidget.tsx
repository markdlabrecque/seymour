import { useEffect, useState, type KeyboardEvent } from 'react';

import FieldError, { errorId } from './FieldError';
import { inputClass, type WidgetProps } from './types';

const SEARCH_DELAY_MS = 200;

async function fetchSuggestions(url: string, q: string, signal: AbortSignal): Promise<string[]> {
    const response = await fetch(`${url}?${new URLSearchParams({ q })}`, {
        headers: { Accept: 'application/json' },
        signal,
    });
    if (!response.ok) throw new Error(`Suggestions request failed with ${response.status}`);

    return (await response.json()) as string[];
}

/** Trims a typed word and collapses the spaces inside it, as the server does. */
function clean(word: string) {
    return word.split(/\s+/).filter(Boolean).join(' ');
}

/** The tags on an entry, typed or picked from the tags already in use. */
export default function TagsWidget({ schema, value, onChange, error }: WidgetProps<'tags'>) {
    const { name, label, config } = schema;
    const tags = Array.isArray(value) ? (value as string[]) : [];

    const [text, setText] = useState('');
    const [open, setOpen] = useState(false);
    const [suggestions, setSuggestions] = useState<string[]>([]);
    // The highlighted option, or -1 while the editor hasn't moved onto one.
    const [active, setActive] = useState(-1);
    const [failed, setFailed] = useState(false);
    const [notice, setNotice] = useState('');

    const taken = new Set(tags.map((tag) => tag.toLowerCase()));
    const options = suggestions.filter((suggestion) => !taken.has(suggestion.toLowerCase()));

    useEffect(() => {
        if (!open) return;
        const controller = new AbortController();
        const timer = setTimeout(() => {
            fetchSuggestions(config.suggestionsUrl, clean(text), controller.signal)
                .then((found) => {
                    setSuggestions(found);
                    setActive(-1);
                    setFailed(false);
                })
                .catch(() => !controller.signal.aborted && setFailed(true));
        }, SEARCH_DELAY_MS);
        return () => {
            clearTimeout(timer);
            controller.abort();
        };
    }, [config.suggestionsUrl, open, text]);

    const activeId = open && active >= 0 && options[active] !== undefined ? `${name}-option-${active}` : undefined;

    // Focus stays on the input, so the list doesn't scroll to the highlighted option by itself.
    useEffect(() => {
        if (activeId) document.getElementById(activeId)?.scrollIntoView({ block: 'nearest' });
    }, [activeId]);

    function add(word: string) {
        setOpen(false);
        const cleaned = clean(word);
        if (!cleaned) {
            setText('');
            return;
        }
        // A word that differs from a tag in use only in capitals takes that tag's spelling.
        const spelled = suggestions.find((suggestion) => suggestion.toLowerCase() === cleaned.toLowerCase()) ?? cleaned;

        if (taken.has(spelled.toLowerCase())) {
            setNotice(`“${spelled}” is already added.`);
        } else if (spelled.length > config.maxLength) {
            setNotice(`A tag may have at most ${config.maxLength} characters.`);
            return;
        } else if (tags.length >= config.maxTags) {
            setNotice(`Use at most ${config.maxTags} tags.`);
            return;
        } else {
            onChange([...tags, spelled]);
            setNotice(`Added ${spelled}.`);
        }
        setText('');
    }

    function remove(index: number) {
        setNotice(`Removed ${tags[index]}.`);
        onChange(tags.filter((_, position) => position !== index));
    }

    function onKeyDown(event: KeyboardEvent<HTMLInputElement>) {
        const count = options.length;

        if (event.key === 'ArrowDown' || event.key === 'ArrowUp') {
            event.preventDefault();
            if (!open) setOpen(true);
            else if (count > 0)
                setActive(event.key === 'ArrowDown' ? (active + 1) % count : (active + count - 1) % count);
        } else if (event.key === 'Enter') {
            // Otherwise Enter would submit the whole form.
            event.preventDefault();
            add(open ? (options[active] ?? text) : text);
        } else if (event.key === ',') {
            event.preventDefault();
            add(text);
        } else if (event.key === 'Escape' && open) {
            event.preventDefault();
            setOpen(false);
        } else if (event.key === 'Backspace' && text === '' && tags.length > 0) {
            remove(tags.length - 1);
        }
    }

    const listId = `${name}-options`;
    const hintId = `${name}-hint`;

    return (
        <div>
            <label htmlFor={name} className="block text-sm font-medium">
                {label}
            </label>
            {tags.length > 0 && (
                <ul aria-label={`Added ${label.toLowerCase()}`} className="mt-1 flex flex-wrap gap-2">
                    {tags.map((tag, index) => (
                        <li
                            key={tag.toLowerCase()}
                            className="flex items-center gap-1 rounded-full bg-zinc-100 py-1 pr-1 pl-3 text-sm"
                        >
                            <span>{tag}</span>
                            <button
                                type="button"
                                onClick={() => remove(index)}
                                aria-label={`Remove ${tag}`}
                                className="rounded-full px-2 text-zinc-600 hover:bg-zinc-200 focus-visible:outline-2 focus-visible:outline-zinc-900"
                            >
                                ×
                            </button>
                        </li>
                    ))}
                </ul>
            )}
            <div className="relative mt-2">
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
                    value={text}
                    onChange={(event) => {
                        setText(event.target.value);
                        setOpen(true);
                    }}
                    onClick={() => setOpen(true)}
                    onBlur={() => {
                        setOpen(false);
                        add(text);
                    }}
                    onKeyDown={onKeyDown}
                    className={inputClass}
                />
                <div
                    id={listId}
                    // A native select or datalist can't show matches fetched as the editor types.
                    // oxlint-disable-next-line jsx-a11y/prefer-tag-over-role
                    role="listbox"
                    tabIndex={-1}
                    aria-label={`${label} in use`}
                    hidden={!open || options.length === 0}
                    // Keeps focus in the input, whose blur would add the typed word before a click lands.
                    onMouseDown={(event) => event.preventDefault()}
                    className="absolute z-10 mt-1 max-h-60 w-full overflow-auto rounded-md border border-zinc-300 bg-white py-1 shadow-lg"
                >
                    {options.map((option, index) => (
                        // The input keeps focus and handles the keys for every option.
                        // oxlint-disable-next-line jsx-a11y/click-events-have-key-events
                        <div
                            key={option}
                            id={`${name}-option-${index}`}
                            // An `<option>` only works inside a select or datalist.
                            // oxlint-disable-next-line jsx-a11y/prefer-tag-over-role
                            role="option"
                            tabIndex={-1}
                            aria-selected={index === active}
                            onMouseEnter={() => setActive(index)}
                            onClick={() => add(option)}
                            className={`cursor-pointer px-3 py-2 ${index === active ? 'bg-zinc-100' : ''}`}
                        >
                            {option}
                        </div>
                    ))}
                </div>
            </div>
            <p id={hintId} className="mt-1 text-sm text-zinc-500">
                {failed
                    ? 'The tags in use could not be loaded. You can still type new ones.'
                    : `Press Enter or comma to add a tag. Up to ${config.maxTags} tags of ${config.maxLength} characters.`}
            </p>
            <output className="sr-only">{notice}</output>
            <FieldError name={name} error={error} />
        </div>
    );
}

import { useEffect, useState } from 'react';

import { slugify } from '@/lib/slug';

import FieldError, { errorId } from './FieldError';
import { inputClass, type WidgetProps } from './types';

export default function SlugWidget({ schema, value, onChange, error, source }: WidgetProps<'slug'>) {
    const { name, label, config } = schema;
    const hintId = `${name}-hint`;
    // Whether the slug is the editor's own words, which nothing may replace.
    // A form restored from a browser copy arrives with an address the title may not give.
    const [typed, setTyped] = useState(
        () => source !== undefined && value !== '' && value !== slugify(source, config.maxLength),
    );
    // Just cleared, with the cursor still in it: filling now would put back what the editor is replacing.
    const [cleared, setCleared] = useState(false);
    const filled =
        source === undefined || typed || cleared || config.locked ? undefined : slugify(source, config.maxLength);

    useEffect(() => {
        if (filled !== undefined && filled !== value) onChange(filled);
    }, [filled, value, onChange]);

    return (
        <div>
            <label htmlFor={name} className="block text-sm font-medium">
                {label}
            </label>
            <div className="mt-1 flex items-stretch">
                <span className="flex shrink-0 items-center rounded-l-md border border-r-0 border-zinc-300 bg-zinc-100 px-3 text-sm text-zinc-500">
                    {config.prefix}
                </span>
                <input
                    id={name}
                    type="text"
                    value={typeof value === 'string' ? value : ''}
                    maxLength={config.maxLength}
                    disabled={config.locked}
                    onChange={(event) => {
                        setTyped(event.target.value !== '');
                        setCleared(event.target.value === '');
                        onChange(event.target.value);
                    }}
                    onBlur={() => setCleared(false)}
                    aria-invalid={error ? true : undefined}
                    aria-describedby={[error ? errorId(name) : '', hintId].join(' ').trim()}
                    className={`${inputClass} rounded-l-none`}
                />
            </div>
            <p id={hintId} className="mt-1 text-sm text-zinc-500">
                {config.locked ? config.lockedHint : config.hint}
            </p>
            <FieldError name={name} error={error} />
        </div>
    );
}

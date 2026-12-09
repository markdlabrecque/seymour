import FieldError, { errorId } from './FieldError';
import { inputClass, type WidgetProps } from './types';

export default function SlugWidget({ schema, value, onChange, error }: WidgetProps<'slug'>) {
    const { name, label, config } = schema;
    const hintId = `${name}-hint`;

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
                    onChange={(event) => onChange(event.target.value)}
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

import FieldError, { errorId } from './FieldError';
import type { WidgetProps } from './types';

export default function BooleanWidget({ schema, value, onChange, error }: WidgetProps<'boolean'>) {
    const { name, label } = schema;

    return (
        <div>
            <label htmlFor={name} className="flex items-center gap-2 text-sm font-medium">
                <input
                    id={name}
                    type="checkbox"
                    checked={value === true}
                    onChange={(event) => onChange(event.target.checked)}
                    aria-invalid={error ? true : undefined}
                    aria-describedby={error ? errorId(name) : undefined}
                    className="size-4 accent-zinc-900"
                />
                {label}
            </label>
            <FieldError name={name} error={error} />
        </div>
    );
}

import FieldError, { errorId } from './FieldError';
import { inputClass, type WidgetProps } from './types';

export default function DateWidget({ schema, value, onChange, error }: WidgetProps<'date'>) {
    const { name, label } = schema;

    return (
        <div>
            <label htmlFor={name} className="block text-sm font-medium">
                {label}
            </label>
            <input
                id={name}
                type="date"
                value={typeof value === 'string' ? value : ''}
                onChange={(event) => onChange(event.target.value || null)}
                aria-invalid={error ? true : undefined}
                aria-describedby={error ? errorId(name) : undefined}
                className={`${inputClass} mt-1`}
            />
            <FieldError name={name} error={error} />
        </div>
    );
}

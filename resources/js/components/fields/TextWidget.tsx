import FieldError, { errorId } from './FieldError';
import { inputClass, type WidgetProps } from './types';

export default function TextWidget({ schema, value, onChange, error }: WidgetProps<'text'>) {
    const { name, label, config } = schema;

    return (
        <div>
            <label htmlFor={name} className="block text-sm font-medium">
                {label}
            </label>
            <input
                id={name}
                type="text"
                value={typeof value === 'string' ? value : ''}
                maxLength={config.maxLength ?? undefined}
                onChange={(event) => onChange(event.target.value)}
                aria-invalid={error ? true : undefined}
                aria-describedby={error ? errorId(name) : undefined}
                className={`${inputClass} mt-1`}
            />
            <FieldError name={name} error={error} />
        </div>
    );
}

import type { ChangeEvent } from 'react';

import FieldError, { errorId } from './FieldError';
import { inputClass, type WidgetProps } from './types';

export default function TextWidget({ schema, value, onChange, error }: WidgetProps<'text'>) {
    const { name, label, config } = schema;
    const control = {
        id: name,
        value: typeof value === 'string' ? value : '',
        maxLength: config.maxLength ?? undefined,
        onChange: (event: ChangeEvent<HTMLInputElement | HTMLTextAreaElement>) => onChange(event.target.value),
        'aria-invalid': error ? true : undefined,
        'aria-describedby': error ? errorId(name) : undefined,
        className: `${inputClass} mt-1`,
    };

    return (
        <div>
            <label htmlFor={name} className="block text-sm font-medium">
                {label}
            </label>
            {config.multiline ? <textarea {...control} rows={3} /> : <input {...control} type="text" />}
            <FieldError name={name} error={error} />
        </div>
    );
}

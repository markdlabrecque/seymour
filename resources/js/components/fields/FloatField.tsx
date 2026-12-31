import type { ComponentProps } from 'react';

import FieldError, { errorId } from './FieldError';
import { inputClass } from './types';

type Control = Omit<ComponentProps<'input'>, 'id' | 'placeholder' | 'className'>;

interface Props extends Control {
    id: string;
    label: string;
    error?: string | undefined;
    /** A text area instead of a line. */
    multiline?: boolean;
    rows?: number;
}

/** A text field whose label sits inside it and lifts out of the way once there is text or focus. */
export default function FloatField({ id, label, error, multiline, rows, ...control }: Props) {
    const props = {
        id,
        // The label floats on `:placeholder-shown`, which needs a placeholder to be there.
        placeholder: ' ',
        'aria-invalid': error ? true : undefined,
        'aria-describedby': error ? errorId(id) : undefined,
        className: `${inputClass} peer pt-6 pb-2`,
    };

    return (
        <div>
            <div className="relative">
                {multiline ? (
                    <textarea {...(control as ComponentProps<'textarea'>)} {...props} rows={rows} />
                ) : (
                    <input type="text" {...control} {...props} />
                )}
                <label
                    htmlFor={id}
                    className="pointer-events-none absolute top-3.5 left-3.5 origin-left text-muted transition duration-300 ease-spring peer-not-placeholder-shown:-translate-y-2.5 peer-not-placeholder-shown:scale-75 peer-focus:-translate-y-2.5 peer-focus:scale-75 peer-focus:text-accent peer-aria-invalid:text-danger"
                >
                    {label}
                </label>
            </div>
            <FieldError name={id} error={error} />
        </div>
    );
}

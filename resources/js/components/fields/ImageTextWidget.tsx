import { useEffect, useRef, useState } from 'react';

import FieldError, { errorId } from './FieldError';
import { ImagePicker } from './MediaWidget';
import { inputClass, type WidgetProps } from './types';

interface Row {
    image_id: number | null;
    text: string | null;
}

const button =
    'rounded-full border border-line bg-surface px-3 py-1.5 text-sm font-medium hover:bg-sunk transition duration-200 active:scale-[0.97] focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-accent disabled:opacity-40 disabled:hover:bg-pop';

/** A key for each row that stays with it as it moves. Rows the server added or dropped count from the end. */
function useRowKeys(length: number) {
    const [keys, setKeys] = useState(() => Array.from({ length }, (_, index) => index));

    if (keys.length !== length) {
        const next = Math.max(-1, ...keys) + 1;
        setKeys(Array.from({ length }, (_, index) => keys[index] ?? next + index - keys.length));
    }

    return [keys, setKeys] as const;
}

/** Rows of an image and plain text, which the editor adds, removes and reorders. */
export default function ImageTextWidget({ schema, value, onChange, errors }: WidgetProps<'imageText'>) {
    const { name, label, config } = schema;
    const rows = Array.isArray(value) ? (value as Row[]) : [];
    const [keys, setKeys] = useRowKeys(rows.length);
    const [notice, setNotice] = useState('');

    // An error's path counts the rows as they were sent, so each stays with its row when rows move.
    const signature = JSON.stringify(errors);
    const [answered, setAnswered] = useState({ signature, keys });
    if (answered.signature !== signature) setAnswered({ signature, keys });

    // The control to focus once the rows have redrawn.
    const focusNext = useRef<string | null>(null);
    useEffect(() => {
        if (!focusNext.current) return;
        document.getElementById(focusNext.current)?.focus();
        focusNext.current = null;
    });

    const addId = `${name}.add`;

    function change(next: Row[], nextKeys: number[]) {
        setKeys(nextKeys);
        onChange(next);
    }

    function add() {
        focusNext.current = `${name}.${rows.length}.image_id`;
        setNotice(`Added row ${rows.length + 1}.`);
        change([...rows, { image_id: null, text: null }], [...keys, Math.max(-1, ...keys) + 1]);
    }

    function move(from: number, to: number) {
        const next = [...rows];
        const nextKeys = [...keys];
        next.splice(to, 0, ...next.splice(from, 1));
        nextKeys.splice(to, 0, ...nextKeys.splice(from, 1));
        // The pressed button is disabled at either end, where its opposite takes the focus.
        const up = to < from ? to > 0 : to === rows.length - 1;
        focusNext.current = `${name}.${to}.${up ? 'up' : 'down'}`;
        setNotice(`Moved row ${from + 1} to position ${to + 1}.`);
        change(next, nextKeys);
    }

    function remove(index: number) {
        const left = rows.length - 1;
        focusNext.current = left ? `${name}.${Math.min(index, left - 1)}.image_id` : addId;
        setNotice(`Removed row ${index + 1}.`);
        change(
            rows.filter((_, position) => position !== index),
            keys.filter((_, position) => position !== index),
        );
    }

    return (
        <fieldset aria-describedby={errors[name] ? errorId(name) : undefined}>
            <legend className="text-sm font-medium">{label}</legend>
            {rows.length > 0 && (
                <ol className="mt-1 space-y-3">
                    {rows.map((row, index) => {
                        const key = keys[index] ?? index;
                        const sentAs = answered.keys.indexOf(key);
                        const errorAt = (part: string) => (sentAs < 0 ? undefined : errors[`${name}.${sentAs}${part}`]);

                        return (
                            <li key={key} className="rounded-lg border border-line bg-surface p-4">
                                <div className="flex flex-wrap items-center justify-between gap-2">
                                    <span className="text-sm font-medium text-muted">Row {index + 1}</span>
                                    <div className="flex flex-wrap gap-2">
                                        <button
                                            type="button"
                                            id={`${name}.${index}.up`}
                                            className={button}
                                            disabled={index === 0}
                                            aria-label={`Move row ${index + 1} up`}
                                            onClick={() => move(index, index - 1)}
                                        >
                                            Up
                                        </button>
                                        <button
                                            type="button"
                                            id={`${name}.${index}.down`}
                                            className={button}
                                            disabled={index === rows.length - 1}
                                            aria-label={`Move row ${index + 1} down`}
                                            onClick={() => move(index, index + 1)}
                                        >
                                            Down
                                        </button>
                                        <button
                                            type="button"
                                            className={button}
                                            aria-label={`Remove row ${index + 1}`}
                                            onClick={() => remove(index)}
                                        >
                                            Remove
                                        </button>
                                    </div>
                                </div>
                                <RowInputs
                                    name={`${name}.${index}`}
                                    row={row}
                                    libraryUrl={config.libraryUrl}
                                    maxLength={config.maxLength}
                                    onChange={(part) =>
                                        onChange(
                                            rows.map((other, at) => (at === index ? { ...other, ...part } : other)),
                                        )
                                    }
                                    rowError={errorAt('')}
                                    imageError={errorAt('.image_id')}
                                    textError={errorAt('.text')}
                                />
                            </li>
                        );
                    })}
                </ol>
            )}
            <button
                type="button"
                id={addId}
                disabled={rows.length >= config.maxRows}
                className={`${button} ${rows.length ? 'mt-3' : 'mt-1'}`}
                onClick={add}
            >
                Add image and text
            </button>
            {rows.length >= config.maxRows && (
                <p className="mt-1 text-sm text-muted">
                    {config.maxRows} rows is the most {config.holder} takes.
                </p>
            )}
            <output className="sr-only">{notice}</output>
            <FieldError name={name} error={errors[name]} />
        </fieldset>
    );
}

interface RowInputsProps {
    name: string;
    row: Row;
    libraryUrl: string;
    maxLength: number;
    onChange: (part: Partial<Row>) => void;
    rowError: string | undefined;
    imageError: string | undefined;
    textError: string | undefined;
}

function RowInputs(props: RowInputsProps) {
    const { name, row, onChange, textError } = props;
    const [open, setOpen] = useState(false);
    const textId = `${name}.text`;

    return (
        <>
            <div className="mt-3 grid items-start gap-4 sm:grid-cols-2 [&>*]:min-w-0">
                <ImagePicker
                    name={`${name}.image_id`}
                    label="Image"
                    libraryUrl={props.libraryUrl}
                    value={row.image_id}
                    onChange={(image) => onChange({ image_id: image })}
                    error={props.imageError}
                    open={open}
                    onOpenChange={setOpen}
                />
                <div>
                    <label htmlFor={textId} className="block text-sm font-medium">
                        Text
                    </label>
                    <textarea
                        id={textId}
                        rows={6}
                        maxLength={props.maxLength}
                        value={row.text ?? ''}
                        // The server stores no text as null, so an emptied box matches it.
                        onChange={(event) => onChange({ text: event.target.value || null })}
                        aria-invalid={textError ? true : undefined}
                        aria-describedby={textError ? errorId(textId) : undefined}
                        className={`${inputClass} mt-1`}
                    />
                    <FieldError name={textId} error={textError} />
                </div>
            </div>
            <FieldError name={name} error={props.rowError} />
        </>
    );
}

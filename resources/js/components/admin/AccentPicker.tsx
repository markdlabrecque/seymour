import { router, usePage } from '@inertiajs/react';

import { accents, showAccent, useAccent } from '@/lib/accents';

/** The editor's own colour combination. A pick shows at once and is saved behind it. */
export default function AccentPicker() {
    const current = useAccent(usePage().props.auth.user?.accent);

    function choose(value: string) {
        if (value === current) return;
        showAccent(value);
        router.put(
            '/admin/account/accent',
            { accent: value },
            // A refusal ends the pick, and the saved colours come back.
            { preserveScroll: true, onFinish: () => showAccent(null) },
        );
    }

    return (
        <fieldset className="mt-4">
            <legend className="sr-only">Colours</legend>
            <div className="grid gap-3 sm:grid-cols-3">
                {accents.map(({ value, label, colours }) => (
                    // oxlint-disable-next-line jsx-a11y/label-has-associated-control -- the name sits in the spans beside the radio, inside this label
                    <label
                        key={value}
                        data-accent={value}
                        className="group flex cursor-pointer items-center gap-3 rounded-2xl border border-line bg-surface p-3 backdrop-blur transition duration-300 ease-spring hover:-translate-y-0.5 has-checked:border-accent has-checked:bg-accent-soft has-focus-visible:outline-2 has-focus-visible:outline-offset-2 has-focus-visible:outline-accent"
                    >
                        <input
                            type="radio"
                            name="accent"
                            value={value}
                            checked={value === current}
                            onChange={() => choose(value)}
                            className="sr-only"
                        />
                        <span
                            aria-hidden="true"
                            className="size-10 shrink-0 rounded-full bg-linear-to-br from-accent to-accent2 shadow-md transition duration-300 ease-spring group-has-checked:scale-110"
                        />
                        <span className="min-w-0">
                            <span className="block font-medium">{label}</span>
                            <span className="block text-sm text-muted">{colours}</span>
                        </span>
                    </label>
                ))}
            </div>
        </fieldset>
    );
}

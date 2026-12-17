import { Form, usePage } from '@inertiajs/react';

import FieldError, { errorId } from '@/components/fields/FieldError';
import { inputClass } from '@/components/fields/types';
import AdminLayout from '@/layouts/AdminLayout';
import { formatLocalTime, useTimeZone } from '@/lib/date';

interface PasswordForm {
    current_password: string;
    password: string;
    password_confirmation: string;
}

const fields = [
    { name: 'current_password', label: 'Current password', autoComplete: 'current-password' },
    { name: 'password', label: 'New password', autoComplete: 'new-password' },
    { name: 'password_confirmation', label: 'Confirm new password', autoComplete: 'new-password' },
] as const;

export default function Edit() {
    const { backup } = usePage().props;
    // The editor's own zone; unknown while rendering on the server.
    const timeZone = useTimeZone();

    return (
        <AdminLayout>
            <h1 className="text-2xl font-semibold tracking-tight">Account</h1>
            <section aria-labelledby="backups" className="mt-6">
                <h2 id="backups" className="text-lg font-semibold">
                    Backups
                </h2>
                <p className="mt-1 text-sm text-zinc-600">
                    {backup?.madeAt
                        ? timeZone && (
                              <>
                                  Last backup: <time dateTime={backup.madeAt}>{formatLocalTime(backup.madeAt)}</time>
                                  {` (${timeZone})`}
                              </>
                          )
                        : backup?.state === 'unknown'
                          ? 'Could not check the backup folder.'
                          : 'No backup has been made yet.'}
                </p>
            </section>
            <h2 className="mt-8 text-lg font-semibold">Password</h2>
            <Form<PasswordForm>
                action="/admin/account"
                method="put"
                resetOnSuccess
                resetOnError
                options={{ preserveScroll: true }}
                className="mt-4 max-w-sm space-y-5"
            >
                {({ errors, processing }) => (
                    <>
                        {fields.map(({ name, label, autoComplete }) => (
                            <div key={name}>
                                <label htmlFor={name} className="block text-sm font-medium">
                                    {label}
                                </label>
                                <input
                                    id={name}
                                    name={name}
                                    type="password"
                                    autoComplete={autoComplete}
                                    required
                                    aria-invalid={errors[name] ? true : undefined}
                                    aria-describedby={errors[name] ? errorId(name) : undefined}
                                    className={`${inputClass} mt-1`}
                                />
                                <FieldError name={name} error={errors[name]} />
                            </div>
                        ))}
                        <button
                            type="submit"
                            disabled={processing}
                            className="rounded-md bg-zinc-900 px-4 py-2 font-medium text-white hover:bg-zinc-700 focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-zinc-900 disabled:opacity-60"
                        >
                            {processing ? 'Saving…' : 'Change password'}
                        </button>
                    </>
                )}
            </Form>
        </AdminLayout>
    );
}

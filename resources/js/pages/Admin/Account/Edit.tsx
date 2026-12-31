import { Form, usePage } from '@inertiajs/react';

import AccentPicker from '@/components/admin/AccentPicker';
import FloatField from '@/components/fields/FloatField';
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
                <p className="mt-1 text-sm text-muted">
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
            <section aria-labelledby="colours" className="mt-8">
                <h2 id="colours" className="text-lg font-semibold">
                    Colours
                </h2>
                <p className="mt-1 text-sm text-muted">
                    The colours of the admin for you. Other editors keep their own.
                </p>
                <AccentPicker />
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
                            <FloatField
                                key={name}
                                id={name}
                                name={name}
                                label={label}
                                type="password"
                                autoComplete={autoComplete}
                                required
                                error={errors[name]}
                            />
                        ))}
                        <button
                            type="submit"
                            disabled={processing}
                            className="rounded-full bg-accent px-4 py-2 font-medium text-accent-fg hover:brightness-110 transition duration-200 active:scale-[0.97] focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-accent disabled:opacity-60"
                        >
                            {processing ? 'Saving…' : 'Change password'}
                        </button>
                    </>
                )}
            </Form>
        </AdminLayout>
    );
}

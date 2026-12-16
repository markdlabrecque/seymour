import { Form } from '@inertiajs/react';

import FieldError, { errorId } from '@/components/fields/FieldError';
import { inputClass } from '@/components/fields/types';
import AdminLayout from '@/layouts/AdminLayout';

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
    return (
        <AdminLayout>
            <h1 className="text-2xl font-semibold tracking-tight">Account</h1>
            <Form<PasswordForm>
                action="/admin/account"
                method="put"
                resetOnSuccess
                resetOnError
                options={{ preserveScroll: true }}
                className="mt-6 max-w-sm space-y-5"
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

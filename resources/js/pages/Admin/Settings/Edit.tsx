import { Form, usePage } from '@inertiajs/react';

import FieldError, { errorId } from '@/components/fields/FieldError';
import { inputClass } from '@/components/fields/types';
import AdminLayout from '@/layouts/AdminLayout';

interface SettingsForm {
    name: string;
}

export default function Edit() {
    const { name } = usePage().props;

    return (
        <AdminLayout>
            <h1 className="text-2xl font-semibold tracking-tight">Settings</h1>
            <Form<SettingsForm>
                action="/admin/settings"
                method="put"
                options={{ preserveScroll: true }}
                className="mt-6 max-w-sm space-y-5"
            >
                {({ errors, processing }) => (
                    <>
                        <div>
                            <label htmlFor="name" className="block text-sm font-medium">
                                Site name
                            </label>
                            <input
                                id="name"
                                name="name"
                                type="text"
                                defaultValue={name}
                                required
                                maxLength={60}
                                aria-invalid={errors.name ? true : undefined}
                                aria-describedby={errors.name ? errorId('name') : undefined}
                                className={`${inputClass} mt-1`}
                            />
                            <FieldError name="name" error={errors.name} />
                        </div>
                        <button
                            type="submit"
                            disabled={processing}
                            className="rounded-md bg-zinc-900 px-4 py-2 font-medium text-white hover:bg-zinc-700 focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-zinc-900 disabled:opacity-60"
                        >
                            {processing ? 'Saving…' : 'Save'}
                        </button>
                    </>
                )}
            </Form>
        </AdminLayout>
    );
}

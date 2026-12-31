import { Form, usePage } from '@inertiajs/react';

import FloatField from '@/components/fields/FloatField';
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
                        <FloatField
                            id="name"
                            name="name"
                            label="Site name"
                            defaultValue={name}
                            required
                            maxLength={60}
                            error={errors.name}
                        />
                        <button
                            type="submit"
                            disabled={processing}
                            className="rounded-full bg-accent px-4 py-2 font-medium text-accent-fg hover:brightness-110 transition duration-200 active:scale-[0.97] focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-accent disabled:opacity-60"
                        >
                            {processing ? 'Saving…' : 'Save'}
                        </button>
                    </>
                )}
            </Form>
        </AdminLayout>
    );
}

import AdminLayout from '@/layouts/AdminLayout';

export default function Dashboard() {
    return (
        <AdminLayout>
            <h1 className="text-2xl font-semibold tracking-tight">Admin</h1>
            <p className="mt-2 text-zinc-600">You're signed in. Article editing arrives in the next change.</p>
        </AdminLayout>
    );
}

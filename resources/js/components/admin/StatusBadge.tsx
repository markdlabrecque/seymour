import type { PublicationStatus } from '@/components/fields/schema';

const badges: Record<PublicationStatus, { label: string; colors: string }> = {
    draft: { label: 'Draft', colors: 'bg-zinc-200 text-zinc-700' },
    scheduled: { label: 'Scheduled', colors: 'bg-blue-100 text-blue-800' },
    published: { label: 'Published', colors: 'bg-green-100 text-green-800' },
};

export default function StatusBadge({ status }: { status: PublicationStatus }) {
    const { label, colors } = badges[status];

    return (
        <span className={`inline-flex items-center rounded-full px-2 py-0.5 text-xs font-medium ${colors}`}>
            {label}
        </span>
    );
}

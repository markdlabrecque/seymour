import type { PublicationStatus } from '@/components/fields/schema';

export default function StatusBadge({ status }: { status: PublicationStatus }) {
    return status === 'published' ? (
        <span className="inline-flex items-center rounded-full bg-green-100 px-2 py-0.5 text-xs font-medium text-green-800">
            Published
        </span>
    ) : (
        <span className="inline-flex items-center rounded-full bg-zinc-200 px-2 py-0.5 text-xs font-medium text-zinc-700">
            Draft
        </span>
    );
}

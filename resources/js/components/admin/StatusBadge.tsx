import type { PublicationStatus } from '@/components/fields/schema';

const badges: Record<PublicationStatus, { label: string; colors: string; dot: string }> = {
    draft: { label: 'Draft', colors: 'bg-sunk text-muted', dot: '' },
    // A scheduled entry is waiting, so its dot slowly pulses.
    scheduled: { label: 'Scheduled', colors: 'bg-info-soft text-info', dot: 'animate-pulse-dot' },
    published: { label: 'Published', colors: 'bg-ok-soft text-ok', dot: '' },
};

export default function StatusBadge({ status }: { status: PublicationStatus }) {
    const { label, colors, dot } = badges[status];

    return (
        <span className={`inline-flex items-center gap-1.5 rounded-full px-2.5 py-0.5 text-xs font-medium ${colors}`}>
            <span aria-hidden="true" className={`size-1.5 rounded-full bg-current ${dot}`} />
            {label}
        </span>
    );
}

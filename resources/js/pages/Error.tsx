import { Link } from '@inertiajs/react';

import SiteLayout from '@/layouts/SiteLayout';

interface Props {
    error: {
        status: number;
        message: string;
    };
}

const sentences: Record<number, string> = {
    403: 'You don’t have access to this page.',
    404: 'There is no page at this address.',
    405: 'This address can’t be used that way.',
    419: 'This page has expired, so reload it and try again.',
    429: 'There were too many requests, so wait a moment and try again.',
    500: 'Something went wrong on our side.',
    503: 'The site is unavailable for a short while.',
};

export default function Error({ error }: Props) {
    return (
        <SiteLayout fixedLinksOnly>
            <p className="text-sm font-medium text-zinc-500">{error.status}</p>
            <h1 className="mt-2 text-2xl font-semibold tracking-tight">
                {sentences[error.status] ?? 'This page couldn’t be shown.'}
            </h1>
            <p className="mt-6">
                <Link href="/" className="text-sm underline underline-offset-4">
                    Go to the front page
                </Link>
            </p>
        </SiteLayout>
    );
}

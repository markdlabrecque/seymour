import type { Failure } from '@/components/admin/saveFailure';

/** Always rendered, so that screen readers hear a message that arrives in it. */
export default function SaveFailure({ failure }: { failure: Failure | null }) {
    return (
        <output className="text-sm text-red-700">
            {failure && (
                <>
                    <strong className="font-semibold">{failure.label}.</strong>{' '}
                    {failure.reason.signedOut ? (
                        <>
                            You are signed out. {/* A new tab keeps this one, and everything typed in it. */}
                            <a href="/login" target="_blank" rel="noreferrer" className="underline underline-offset-4">
                                Sign in in a new tab
                            </a>
                            , then press {failure.retry} again.
                        </>
                    ) : (
                        failure.reason.message
                    )}
                </>
            )}
        </output>
    );
}

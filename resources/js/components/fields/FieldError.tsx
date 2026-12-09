export function errorId(name: string) {
    return `${name}-error`;
}

export default function FieldError({ name, error }: { name: string; error: string | undefined }) {
    if (!error) return null;

    return (
        <p id={errorId(name)} className="mt-1 text-sm text-red-700">
            {error}
        </p>
    );
}

import FieldError from './FieldError';

interface Props {
    name: string;
    label: string;
    kind: string;
    error: string | undefined;
}

// The server sent a kind this script has no widget for, such as after a deploy that the open page
// predates. The field keeps its value and is sent back unchanged.
export default function UnknownWidget({ name, label, kind, error }: Props) {
    return (
        <div>
            <span className="block text-sm font-medium">{label}</span>
            <p className="mt-1 rounded-md border border-amber-300 bg-amber-50 px-3 py-2 text-sm text-amber-900">
                Unknown field kind “{kind}”. This field can’t be edited here, and saving keeps its current value. Reload
                the page to get the latest editor.
            </p>
            <FieldError name={name} error={error} />
        </div>
    );
}

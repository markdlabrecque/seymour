import FloatField from './FloatField';
import type { WidgetProps } from './types';

export default function TextWidget({ schema, value, onChange, error }: WidgetProps<'text'>) {
    const { name, label, config } = schema;

    return (
        <FloatField
            id={name}
            label={label}
            error={error}
            multiline={config.multiline}
            rows={3}
            value={typeof value === 'string' ? value : ''}
            maxLength={config.maxLength ?? undefined}
            onChange={(event) => onChange(event.target.value)}
        />
    );
}

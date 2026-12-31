import type { JSONContent } from '@tiptap/core';

import RichTextEditor from '@/components/rich-text/RichTextEditor';

import type { FieldValue, WidgetProps } from './types';

const empty: JSONContent = { type: 'doc', content: [{ type: 'paragraph' }] };

function isDocument(value: FieldValue): value is JSONContent {
    return typeof value === 'object' && value !== null && 'type' in value && value.type === 'doc';
}

export default function RichTextWidget({ schema, value, onChange, onLoad, error }: WidgetProps<'richText'>) {
    return (
        <RichTextEditor
            id={schema.name}
            label={schema.label}
            value={isDocument(value) ? value : empty}
            onChange={onChange}
            onLoad={onLoad}
            error={error}
            libraryUrl={schema.config.libraryUrl}
            linkOptionsUrls={schema.config.linkOptionsUrls}
        />
    );
}

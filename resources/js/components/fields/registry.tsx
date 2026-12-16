import { createElement, type ComponentType } from 'react';

import BooleanWidget from './BooleanWidget';
import DateWidget from './DateWidget';
import ImageTextWidget from './ImageTextWidget';
import MediaWidget from './MediaWidget';
import ReferenceWidget from './ReferenceWidget';
import RichTextWidget from './RichTextWidget';
import type { FieldSchema } from './schema';
import SlugWidget from './SlugWidget';
import TagsWidget from './TagsWidget';
import TextWidget from './TextWidget';
import type { FieldKind, SchemaOf, WidgetProps } from './types';
import UnknownWidget from './UnknownWidget';

// One widget per kind in the generated schema: tsc fails when a kind has none.
const widgets: { [K in FieldKind]: ComponentType<WidgetProps<K>> } = {
    text: TextWidget,
    slug: SlugWidget,
    richText: RichTextWidget,
    boolean: BooleanWidget,
    date: DateWidget,
    reference: ReferenceWidget,
    media: MediaWidget,
    imageText: ImageTextWidget,
    tags: TagsWidget,
};

type Rest = Omit<WidgetProps, 'schema'>;

function widget<K extends FieldKind>(kind: K, schema: SchemaOf<K>, rest: Rest) {
    const Widget: ComponentType<WidgetProps<K>> = widgets[kind];
    return createElement(Widget, { schema, ...rest });
}

type Props = Rest & { schema: FieldSchema };

/** Renders the widget for the field's kind, or a notice when this script doesn't know the kind. */
export default function FieldWidget({ schema, ...props }: Props) {
    const kind: string = schema.kind;

    if (!Object.hasOwn(widgets, kind)) {
        return <UnknownWidget name={schema.name} label={schema.label} kind={kind} error={props.error} />;
    }
    return widget(schema.kind, schema, props);
}

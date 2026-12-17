import { NodeViewWrapper, type NodeViewProps } from '@tiptap/react';
import { useId } from 'react';

import { mediaDescription, MediaPreview } from '@/components/admin/MediaUpload';
import { useChosenMedia } from '@/components/fields/MediaWidget';

import { MAX_CAPTION, moveBlock } from './extensions';

/** The image node's options in the editor: where its library entry is read from. */
export interface ImageOptions {
    libraryUrl: string;
}

const button =
    'rounded border border-zinc-300 bg-white px-2 py-1 text-xs font-medium hover:bg-zinc-100 focus-visible:outline-2 focus-visible:outline-zinc-900';

/** A body image in the editor: its thumbnail and alt text from the library, its caption, and buttons to move it. */
export default function RichTextImage({
    node,
    editor,
    getPos,
    updateAttributes,
    deleteNode,
    selected,
    extension,
}: NodeViewProps) {
    const { libraryUrl } = extension.options as ImageOptions;
    const mediaId = node.attrs['mediaId'] as number;
    const caption = (node.attrs['caption'] as string | null) ?? '';
    const chosen = useChosenMedia(libraryUrl, mediaId);
    const captionId = useId();

    function move(direction: -1 | 1) {
        const pos = getPos();
        if (typeof pos !== 'number') return;
        // The move mounts this view afresh, so the pressed button goes and the focus returns to the text.
        if (moveBlock(editor.state, pos, direction, (tr) => editor.view.dispatch(tr))) editor.view.focus();
    }

    return (
        <NodeViewWrapper
            as="figure"
            className={`my-4 rounded-md border bg-zinc-50 p-3 ${
                selected ? 'border-zinc-900 ring-2 ring-zinc-900/20' : 'border-zinc-200'
            }`}
        >
            <div contentEditable={false} className="space-y-2 text-sm">
                {chosen.item ? (
                    <>
                        {/* Only the picture drags the image: in the caption, a drag selects text. */}
                        <div data-drag-handle="" className="w-fit max-w-full cursor-grab">
                            <MediaPreview
                                item={chosen.item}
                                sizes="20rem"
                                className="pointer-events-none block h-auto max-h-48 w-auto max-w-full rounded border border-zinc-200"
                            />
                        </div>
                        <p className="text-zinc-600">Alt text: {mediaDescription(chosen.item)}</p>
                    </>
                ) : chosen.failed ? (
                    <p role="alert" className="text-red-700">
                        This image could not be loaded. If it was deleted from the library, remove it to save the text.
                    </p>
                ) : (
                    <p className="text-zinc-500">Loading image…</p>
                )}
                <div>
                    <label htmlFor={captionId} className="block text-xs font-medium text-zinc-600">
                        Caption
                    </label>
                    <input
                        id={captionId}
                        type="text"
                        value={caption}
                        maxLength={MAX_CAPTION}
                        placeholder="Optional"
                        onChange={(event) => {
                            // oxlint-disable-next-line no-control-regex -- a caption is one line without control characters
                            const next = event.target.value.replace(/[\u0000-\u001f\u007f-\u009f]+/g, ' ');
                            updateAttributes({ caption: next === '' ? null : next });
                        }}
                        onKeyDown={(event) => {
                            // Otherwise Enter would submit the entry's form.
                            if (event.key === 'Enter') event.preventDefault();
                        }}
                        className="mt-0.5 block w-full rounded border border-zinc-300 bg-white px-2 py-1 text-sm"
                    />
                </div>
                <div className="flex flex-wrap gap-2">
                    <button type="button" aria-keyshortcuts="Alt+ArrowUp" onClick={() => move(-1)} className={button}>
                        Move up
                    </button>
                    <button type="button" aria-keyshortcuts="Alt+ArrowDown" onClick={() => move(1)} className={button}>
                        Move down
                    </button>
                    <button
                        type="button"
                        onClick={() => {
                            deleteNode();
                            editor.commands.focus();
                        }}
                        className={button}
                    >
                        Remove image
                    </button>
                </div>
            </div>
        </NodeViewWrapper>
    );
}

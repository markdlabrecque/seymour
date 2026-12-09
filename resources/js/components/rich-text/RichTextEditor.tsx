import type { Editor, JSONContent } from '@tiptap/core';
import { EditorContent, useEditor, useEditorState } from '@tiptap/react';
import { useId, useState, type FormEvent, type ReactNode } from 'react';

import { isAllowedHref, richTextExtensions } from './extensions';

interface Props {
    id: string;
    label: string;
    value: JSONContent;
    onChange: (value: JSONContent) => void;
    /** Receives the document once the editor has normalized it, such as adding a trailing paragraph. */
    onLoad?: (value: JSONContent) => void;
    error?: string;
}

export default function RichTextEditor({ id, label, value, onChange, onLoad, error }: Props) {
    const labelId = `${id}-label`;
    const errorId = `${id}-error`;

    const editor = useEditor({
        extensions: richTextExtensions,
        content: value,
        onCreate: ({ editor }) => {
            // Plugins normalize the document on its first transaction, which would otherwise look
            // like an edit as soon as the editor is clicked. Run it now, outside history and updates...
            editor.view.dispatch(editor.state.tr.setMeta('preventUpdate', true).setMeta('addToHistory', false));
            onLoad?.(editor.getJSON());
        },
        onUpdate: ({ editor }) => onChange(editor.getJSON()),
        editorProps: {
            attributes: {
                id,
                role: 'textbox',
                'aria-multiline': 'true',
                'aria-labelledby': labelId,
                ...(error ? { 'aria-invalid': 'true', 'aria-describedby': errorId } : {}),
                class: 'prose-body min-h-64 px-4 py-3 focus:outline-none',
            },
        },
    });

    return (
        <div>
            <span id={labelId} className="block text-sm font-medium">
                {label}
            </span>
            <div
                className={`mt-1 rounded-md border bg-white shadow-xs focus-within:border-zinc-900 focus-within:outline-2 focus-within:outline-zinc-900/20 ${
                    error ? 'border-red-600' : 'border-zinc-300'
                }`}
            >
                <Toolbar editor={editor} label={label} />
                <EditorContent editor={editor} />
            </div>
            {error && (
                <p id={errorId} className="mt-1 text-sm text-red-700">
                    {error}
                </p>
            )}
        </div>
    );
}

function Toolbar({ editor, label }: { editor: Editor; label: string }) {
    const state = useEditorState({
        editor,
        selector: ({ editor }) => ({
            bold: editor.isActive('bold'),
            italic: editor.isActive('italic'),
            h2: editor.isActive('heading', { level: 2 }),
            h3: editor.isActive('heading', { level: 3 }),
            bulletList: editor.isActive('bulletList'),
            orderedList: editor.isActive('orderedList'),
            blockquote: editor.isActive('blockquote'),
            link: editor.isActive('link'),
            href: (editor.getAttributes('link')['href'] as string | undefined) ?? '',
        }),
    });
    const [linking, setLinking] = useState(false);

    const chain = () => editor.chain().focus();

    // TipTap's focus() waits a frame; focus the editor now, before the link field unmounts...
    function closeLinkForm() {
        editor.view.focus();
        setLinking(false);
    }

    return (
        <div className="border-b border-zinc-200">
            <div role="toolbar" aria-label={`${label} formatting`} className="flex flex-wrap gap-1 p-1.5">
                <ToolButton
                    label="Bold"
                    shortcut="Control+B"
                    active={state.bold}
                    onClick={() => chain().toggleBold().run()}
                >
                    <span className="font-bold">B</span>
                </ToolButton>
                <ToolButton
                    label="Italic"
                    shortcut="Control+I"
                    active={state.italic}
                    onClick={() => chain().toggleItalic().run()}
                >
                    <span className="font-serif italic">I</span>
                </ToolButton>
                <Separator />
                <ToolButton
                    label="Heading 2"
                    shortcut="Control+Alt+2"
                    active={state.h2}
                    onClick={() => chain().toggleHeading({ level: 2 }).run()}
                >
                    H2
                </ToolButton>
                <ToolButton
                    label="Heading 3"
                    shortcut="Control+Alt+3"
                    active={state.h3}
                    onClick={() => chain().toggleHeading({ level: 3 }).run()}
                >
                    H3
                </ToolButton>
                <Separator />
                <ToolButton
                    label="Bulleted list"
                    shortcut="Control+Shift+8"
                    active={state.bulletList}
                    onClick={() => chain().toggleBulletList().run()}
                >
                    • List
                </ToolButton>
                <ToolButton
                    label="Numbered list"
                    shortcut="Control+Shift+7"
                    active={state.orderedList}
                    onClick={() => chain().toggleOrderedList().run()}
                >
                    1. List
                </ToolButton>
                <ToolButton
                    label="Quote"
                    shortcut="Control+Shift+B"
                    active={state.blockquote}
                    onClick={() => chain().toggleBlockquote().run()}
                >
                    “ Quote
                </ToolButton>
                <Separator />
                <ToolButton label="Link" active={state.link || linking} onClick={() => setLinking((open) => !open)}>
                    Link
                </ToolButton>
            </div>
            {linking && (
                <LinkForm
                    key={state.href}
                    href={state.href}
                    onApply={(href) => {
                        chain().extendMarkRange('link').setLink({ href }).run();
                        closeLinkForm();
                    }}
                    onRemove={() => {
                        chain().extendMarkRange('link').unsetLink().run();
                        closeLinkForm();
                    }}
                    onCancel={closeLinkForm}
                />
            )}
        </div>
    );
}

function ToolButton({
    label,
    shortcut,
    active,
    onClick,
    children,
}: {
    label: string;
    shortcut?: string;
    active: boolean;
    onClick: () => void;
    children: ReactNode;
}) {
    return (
        <button
            type="button"
            aria-label={label}
            aria-pressed={active}
            aria-keyshortcuts={shortcut}
            title={shortcut ? `${label} (${shortcut.replaceAll('Control', 'Ctrl')})` : label}
            onClick={onClick}
            className={`min-h-9 min-w-9 rounded px-2 text-sm font-medium focus-visible:outline-2 focus-visible:outline-zinc-900 ${
                active ? 'bg-zinc-900 text-white' : 'text-zinc-700 hover:bg-zinc-100'
            }`}
        >
            {children}
        </button>
    );
}

function Separator() {
    return <span aria-hidden="true" className="mx-1 my-1.5 w-px bg-zinc-200" />;
}

function LinkForm({
    href,
    onApply,
    onRemove,
    onCancel,
}: {
    href: string;
    onApply: (href: string) => void;
    onRemove: () => void;
    onCancel: () => void;
}) {
    const inputId = useId();
    const [value, setValue] = useState(href);
    const [invalid, setInvalid] = useState(false);

    function apply(event: FormEvent) {
        event.preventDefault();
        const trimmed = value.trim();
        if (!isAllowedHref(trimmed)) {
            setInvalid(true);
            return;
        }
        onApply(trimmed);
    }

    // A nested <form> would submit the article form, so Enter and Escape are handled on the input.
    return (
        <fieldset className="flex flex-wrap items-end gap-2 border-t border-zinc-200 p-2">
            <legend className="sr-only">Link</legend>
            <div className="min-w-48 grow">
                <label htmlFor={inputId} className="block text-xs font-medium text-zinc-600">
                    Link address
                </label>
                <input
                    id={inputId}
                    type="text"
                    inputMode="url"
                    // oxlint-disable-next-line jsx-a11y/no-autofocus -- the user just asked for this field
                    autoFocus
                    value={value}
                    placeholder="https://… or /articles/…"
                    aria-invalid={invalid || undefined}
                    aria-describedby={invalid ? `${inputId}-error` : undefined}
                    onChange={(event) => {
                        setValue(event.target.value);
                        setInvalid(false);
                    }}
                    onKeyDown={(event) => {
                        if (event.key === 'Enter') apply(event);
                        if (event.key === 'Escape') onCancel();
                    }}
                    className="mt-0.5 block w-full rounded border border-zinc-300 px-2 py-1 text-sm aria-invalid:border-red-600"
                />
                {invalid && (
                    <p id={`${inputId}-error`} className="mt-0.5 text-xs text-red-700">
                        Use an address starting with https://, http://, mailto: or /.
                    </p>
                )}
            </div>
            <button
                type="button"
                onClick={apply}
                className="rounded bg-zinc-900 px-3 py-1 text-sm font-medium text-white focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-zinc-900"
            >
                Apply
            </button>
            {href && (
                <button
                    type="button"
                    onClick={onRemove}
                    className="rounded border border-zinc-300 px-3 py-1 text-sm font-medium hover:bg-zinc-100"
                >
                    Remove link
                </button>
            )}
            <button
                type="button"
                onClick={onCancel}
                className="rounded px-3 py-1 text-sm text-zinc-600 hover:bg-zinc-100"
            >
                Cancel
            </button>
        </fieldset>
    );
}

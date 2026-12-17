import type { Editor, JSONContent } from '@tiptap/core';
import { Fragment, Slice } from '@tiptap/pm/model';
import type { Transaction } from '@tiptap/pm/state';
import { dropPoint } from '@tiptap/pm/transform';
import type { EditorView } from '@tiptap/pm/view';
import { EditorContent, ReactNodeViewRenderer, useEditor, useEditorState } from '@tiptap/react';
import {
    useEffect,
    useMemo,
    useRef,
    useState,
    type Dispatch,
    type FormEvent,
    type KeyboardEvent,
    type ReactNode,
    type SetStateAction,
} from 'react';

import { scrollToClear, stickyInsets, useStickyInset } from '@/components/admin/stickyBars';
import { isAcceptedImage } from '@/components/admin/imageTypes';
import StatusBadge from '@/components/admin/StatusBadge';
import { fetchOptions, SEARCH_DELAY_MS, type EntryOption } from '@/components/fields/entryOptions';
import { ImagePicker } from '@/components/fields/MediaWidget';

import { ImageNode, isAllowedHref, richTextExtensions, storedJson } from './extensions';
import { isLinkSearch, linkShortcut, linkTo } from './link';
import { textPaste } from './markdown';
import { cleanPastedHtml, droppedImagesMessage, transferredFiles } from './paste';
import PastedImageUpload from './PastedImageUpload';
import RichTextImage, { type ImageOptions } from './RichTextImage';

const UNSUPPORTED = 'Only JPEG, PNG, GIF, WebP, BMP or HEIC images can be added here.';

/** Image files pasted or dropped into the text, waiting for alt text, and where the next one goes. */
interface PendingUpload {
    files: { key: number; file: File }[];
    pos: number;
}

interface Props {
    id: string;
    label: string;
    value: JSONContent;
    onChange: (value: JSONContent) => void;
    /** Receives the document once the editor has normalized it, such as adding a trailing paragraph. */
    onLoad?: (value: JSONContent) => void;
    error?: string;
    /** Where body images are picked from. */
    libraryUrl: string;
    /** Where the link box searches entries by title. */
    linkOptionsUrls: string[];
}

export default function RichTextEditor({
    id,
    label,
    value,
    onChange,
    onLoad,
    error,
    libraryUrl,
    linkOptionsUrls,
}: Props) {
    const labelId = `${id}-label`;
    const errorId = `${id}-error`;
    const [notice, setNotice] = useState('');
    const [pending, setPending] = useState<PendingUpload | null>(null);
    const nextFile = useRef(0);
    const [linking, setLinking] = useState(false);
    const [picking, setPicking] = useState(false);
    const linkFieldId = `${id}-link`;
    const [asText] = useState(textPaste);
    const byKeyboard = useRef(false);

    /** Handles a paste or drop of files, and leaves one of text to the editor. */
    function takeFiles(data: DataTransfer | null, pos: number) {
        const files = transferredFiles(data);
        if (!files) return false;
        const accepted = files.filter(isAcceptedImage);
        setNotice(accepted.length < files.length ? UNSUPPORTED : '');
        if (accepted.length > 0) {
            const added = accepted.map((file) => ({ key: nextFile.current++, file }));
            setPending((current) => ({ files: [...(current?.files ?? []), ...added], pos }));
        }
        return true;
    }

    const extensions = useMemo(
        () => [
            ...richTextExtensions.filter((extension) => extension.name !== ImageNode.name),
            ImageNode.extend<ImageOptions>({
                addOptions: () => ({ libraryUrl }),
                addNodeView: () => ReactNodeViewRenderer(RichTextImage),
            }),
            linkShortcut(() => {
                setPicking(false);
                setLinking(true);
                // For a box already open; a new one focuses itself.
                document.getElementById(linkFieldId)?.focus();
            }),
        ],
        [libraryUrl, linkFieldId],
    );

    const editor = useEditor({
        extensions,
        content: value,
        onCreate: ({ editor }) => {
            // Plugins normalize the document on its first transaction, which would otherwise look
            // like an edit as soon as the editor is clicked. Run it now, outside history and updates...
            editor.view.dispatch(editor.state.tr.setMeta('preventUpdate', true).setMeta('addToHistory', false));
            onLoad?.(storedJson(editor.getJSON()));
        },
        onUpdate: ({ editor }) => onChange(storedJson(editor.getJSON())),
        onSelectionUpdate: ({ editor }) => {
            if (byKeyboard.current) clearBars(editor.view);
        },
        editorProps: {
            attributes: {
                id,
                role: 'textbox',
                'aria-multiline': 'true',
                'aria-labelledby': labelId,
                ...(error ? { 'aria-invalid': 'true', 'aria-describedby': errorId } : {}),
                class: 'prose-body min-h-64 px-4 py-3 focus:outline-none',
            },
            transformPastedHTML: (html) => {
                const cleaned = cleanPastedHtml(html);
                setNotice(cleaned.droppedImages > 0 ? droppedImagesMessage(cleaned.droppedImages) : '');
                return cleaned.html;
            },
            transformPastedText: (text, plain) => {
                setNotice('');
                return asText.transformPastedText(text, plain);
            },
            handleScrollToSelection: clearBars,
            // Arrow keys and typing move the caret natively, without asking ProseMirror to scroll, and the
            // browser counts a caret behind a sticky bar as visible. A pointer selection is left where it is.
            handleDOMEvents: {
                keydown: () => {
                    byKeyboard.current = true;
                    return false;
                },
                mousedown: () => {
                    byKeyboard.current = false;
                    return false;
                },
            },
            handlePaste: (view, event, slice) =>
                takeFiles(event.clipboardData, view.state.selection.from) || asText.handlePaste(view, event, slice),
            handleDrop: (view, event) => {
                // A drag that began in the editor moves what it holds, whatever files the browser adds to it.
                if (view.dragging) return false;
                const pos = betweenBlocks(view, event.clientX, event.clientY);
                if (!takeFiles(event.dataTransfer, pos)) return false;
                event.preventDefault();
                return true;
            },
        },
    });

    // The writer may go on typing while the alt text is asked for.
    useEffect(() => {
        function follow({ transaction }: { transaction: Transaction }) {
            if (!transaction.docChanged) return;
            setPending((current) => current && { ...current, pos: transaction.mapping.map(current.pos) });
        }
        editor.on('transaction', follow);
        return () => {
            editor.off('transaction', follow);
        };
    }, [editor]);

    const next = pending?.files[0];

    function dropFirst(pos: number) {
        setPending((current) => {
            const files = current?.files.slice(1) ?? [];
            return files.length > 0 ? { files, pos } : null;
        });
    }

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
                <Toolbar
                    editor={editor}
                    label={label}
                    id={id}
                    libraryUrl={libraryUrl}
                    linkOptionsUrls={linkOptionsUrls}
                    linking={linking}
                    setLinking={setLinking}
                    picking={picking}
                    setPicking={setPicking}
                    linkFieldId={linkFieldId}
                />
                {pending && next && (
                    <PastedImageUpload
                        key={next.key}
                        id={`${id}-paste`}
                        libraryUrl={libraryUrl}
                        file={next.file}
                        remaining={pending.files.length - 1}
                        onUploaded={(item) => {
                            editor
                                .chain()
                                .focus()
                                .insertContentAt(pending.pos, { type: 'image', attrs: { mediaId: item.id } })
                                .run();
                            dropFirst(editor.state.selection.to);
                        }}
                        onCancel={() => {
                            dropFirst(pending.pos);
                            editor.commands.focus();
                        }}
                    />
                )}
                <EditorContent editor={editor} />
            </div>
            <output className="mt-1 block text-sm text-zinc-600 empty:hidden">{notice}</output>
            {error && (
                <p id={errorId} className="mt-1 text-sm text-red-700">
                    {error}
                </p>
            )}
        </div>
    );
}

/** Scrolls the caret out from under the sticky toolbar and Save bar, and says whether it had to. */
function clearBars(view: EditorView): boolean {
    const delta = scrollToClear(view.coordsAtPos(view.state.selection.head), window.innerHeight, stickyInsets());
    if (delta === 0) return false;
    window.scrollBy(0, delta);
    return true;
}

/** Where an image dropped at a point goes: before or after the block there, by the half it lands on. */
function betweenBlocks(view: EditorView, x: number, y: number): number {
    const at = view.posAtCoords({ left: x, top: y })?.pos;
    const image = view.state.schema.nodes['image']?.create();
    if (at === undefined || !image) return view.state.selection.from;

    const $at = view.state.doc.resolve(at);
    let boundary = at;
    if ($at.parent.isTextblock) {
        const block = view.nodeDOM($at.before());
        const rect = block instanceof Element ? block.getBoundingClientRect() : null;
        boundary = rect && y < rect.top + rect.height / 2 ? $at.before() : $at.after();
    }

    return dropPoint(view.state.doc, boundary, new Slice(Fragment.from(image), 0, 0)) ?? at;
}

function Toolbar({
    editor,
    label,
    id,
    libraryUrl,
    linkOptionsUrls,
    linking,
    setLinking,
    picking,
    setPicking,
    linkFieldId,
}: {
    editor: Editor;
    label: string;
    id: string;
    libraryUrl: string;
    linkOptionsUrls: string[];
    linking: boolean;
    setLinking: Dispatch<SetStateAction<boolean>>;
    picking: boolean;
    setPicking: Dispatch<SetStateAction<boolean>>;
    linkFieldId: string;
}) {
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
            code: editor.isActive('code'),
            codeBlock: editor.isActive('codeBlock'),
            link: editor.isActive('link'),
            href: (editor.getAttributes('link')['href'] as string | undefined) ?? '',
            empty: editor.state.selection.empty,
        }),
    });

    const chain = () => editor.chain().focus();
    const bar = useRef<HTMLDivElement>(null);
    useStickyInset(bar, 'top');

    // TipTap's focus() waits a frame; focus the editor now, before the link field unmounts...
    function closeLinkForm() {
        editor.view.focus();
        setLinking(false);
    }

    return (
        <div
            ref={bar}
            data-sticky-bar
            className="sticky top-0 z-10 max-h-[60svh] overflow-y-auto rounded-t-md border-b border-zinc-200 bg-white"
        >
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
                <ToolButton
                    label="Code"
                    shortcut="Control+E"
                    active={state.code}
                    onClick={() => chain().toggleCode().run()}
                >
                    <span className="font-mono">{'</>'}</span>
                </ToolButton>
                <ToolButton
                    label="Code block"
                    shortcut="Control+Alt+C"
                    active={state.codeBlock}
                    onClick={() => chain().toggleCodeBlock().run()}
                >
                    <span className="font-mono">{'{ }'}</span> Code
                </ToolButton>
                <ToolButton label="Divider" active={false} onClick={() => chain().setHorizontalRule().run()}>
                    — Divider
                </ToolButton>
                <Separator />
                <ToolButton
                    label="Link"
                    shortcut="Control+K"
                    active={state.link || linking}
                    onClick={() => {
                        setPicking(false);
                        setLinking((open) => !open);
                    }}
                >
                    Link
                </ToolButton>
                <ToolButton
                    label="Image"
                    active={picking}
                    onClick={() => {
                        setLinking(false);
                        setPicking((open) => !open);
                    }}
                >
                    Image
                </ToolButton>
            </div>
            {picking && (
                <div className="border-t border-zinc-200 p-2">
                    <ImagePicker
                        name={`${id}-image`}
                        label="Insert an image from the library"
                        libraryUrl={libraryUrl}
                        value={null}
                        onChange={(mediaId) => {
                            if (mediaId !== null) chain().insertContent({ type: 'image', attrs: { mediaId } }).run();
                        }}
                        error={undefined}
                        open
                        onOpenChange={(open) => {
                            setPicking(open);
                            // After the picker unmounts, which TipTap's focus() waits for.
                            if (!open) editor.commands.focus();
                        }}
                    />
                </div>
            )}
            {linking && (
                <LinkForm
                    key={state.href}
                    href={state.href}
                    inputId={linkFieldId}
                    optionsUrls={linkOptionsUrls}
                    onPick={(option) => {
                        linkTo(editor, option.url, state.empty && !state.link ? option.title : undefined);
                        closeLinkForm();
                    }}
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

type LinkableOption = EntryOption & { url: string };

const UNPUBLISHED_HINT = 'Visitors get a page not found from this link until it is published.';

function LinkForm({
    href,
    inputId,
    optionsUrls,
    onApply,
    onPick,
    onRemove,
    onCancel,
}: {
    href: string;
    inputId: string;
    optionsUrls: string[];
    onApply: (href: string) => void;
    onPick: (option: LinkableOption) => void;
    onRemove: () => void;
    onCancel: () => void;
}) {
    const [value, setValue] = useState(href);
    const [invalid, setInvalid] = useState(false);
    // The last answered search. `options` is null when it could not be loaded.
    const [found, setFound] = useState<{ query: string; options: LinkableOption[] | null } | null>(null);
    const [active, setActive] = useState(0);

    const query = value.trim();
    const searching = isLinkSearch(query);

    useEffect(() => {
        if (!searching) return;
        const controller = new AbortController();
        const timer = setTimeout(() => {
            Promise.all(optionsUrls.map((url) => fetchOptions(url, { q: query }, controller.signal)))
                .then((lists) => {
                    const options = lists.flat().filter((option): option is LinkableOption => option.url !== null);
                    setFound({ query, options });
                    setActive(0);
                })
                .catch(() => !controller.signal.aborted && setFound({ query, options: null }));
        }, SEARCH_DELAY_MS);
        return () => {
            clearTimeout(timer);
            controller.abort();
        };
    }, [optionsUrls, query, searching]);

    // Earlier matches stay on screen while a new search runs, but Enter waits for its own.
    const pending = searching && found?.query !== query;
    const failed = searching && !pending && found?.options === null;
    const list = searching ? (found?.options ?? null) : null;
    const optionId = (option: EntryOption) => `${inputId}-option-${option.kind}-${option.id}`;
    const current = list?.[active];
    const activeId = current ? optionId(current) : undefined;

    // Focus stays on the input, so the list doesn't scroll to the highlighted option by itself.
    useEffect(() => {
        if (activeId) document.getElementById(activeId)?.scrollIntoView({ block: 'nearest' });
    }, [activeId]);

    function apply(event: FormEvent) {
        event.preventDefault();
        if (!isAllowedHref(query)) {
            setInvalid(true);
            return;
        }
        onApply(query);
    }

    function onKeyDown(event: KeyboardEvent<HTMLInputElement>) {
        const count = list?.length ?? 0;
        if ((event.key === 'ArrowDown' || event.key === 'ArrowUp') && count > 0) {
            event.preventDefault();
            setActive((active + (event.key === 'ArrowDown' ? 1 : count - 1)) % count);
        } else if (event.key === 'Enter') {
            if (pending) {
                event.preventDefault();
            } else if (current) {
                event.preventDefault();
                onPick(current);
            } else {
                apply(event);
            }
        } else if (event.key === 'Escape') {
            event.preventDefault();
            onCancel();
        }
    }

    const listId = `${inputId}-options`;
    const hintId = `${inputId}-hint`;
    const hint = failed
        ? 'The list could not be loaded. Reload the page and try again.'
        : list?.length === 0
          ? 'No matches.'
          : current && current.status !== null && current.status !== 'published'
            ? UNPUBLISHED_HINT
            : '';

    // A nested <form> would submit the article form, so Enter and Escape are handled on the input.
    return (
        <fieldset className="flex flex-wrap items-end gap-2 border-t border-zinc-200 p-2">
            <legend className="sr-only">Link</legend>
            <div className="min-w-48 grow">
                <label htmlFor={inputId} className="block text-xs font-medium text-zinc-600">
                    Link address or title
                </label>
                <input
                    id={inputId}
                    type="text"
                    role="combobox"
                    aria-autocomplete="list"
                    aria-expanded={Boolean(list?.length)}
                    aria-controls={listId}
                    aria-activedescendant={activeId}
                    autoComplete="off"
                    // oxlint-disable-next-line jsx-a11y/no-autofocus -- the user just asked for this field
                    autoFocus
                    value={value}
                    placeholder="Search titles, or https://… or /…"
                    aria-invalid={invalid || undefined}
                    aria-describedby={[invalid ? `${inputId}-error` : '', hintId].join(' ').trim()}
                    onChange={(event) => {
                        setValue(event.target.value);
                        setInvalid(false);
                    }}
                    onKeyDown={onKeyDown}
                    className="mt-0.5 block w-full rounded border border-zinc-300 px-2 py-1 text-sm aria-invalid:border-red-600"
                />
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
            {invalid && (
                <p id={`${inputId}-error`} className="w-full text-xs text-red-700">
                    Use an address starting with https://, http://, mailto: or /.
                </p>
            )}
            <output id={hintId} className="block w-full text-xs text-zinc-600 empty:hidden">
                {hint}
            </output>
            <div
                id={listId}
                // A native select or datalist can't show matches fetched as the editor types.
                // oxlint-disable-next-line jsx-a11y/prefer-tag-over-role
                role="listbox"
                tabIndex={-1}
                aria-label="Articles and pages"
                hidden={!list?.length}
                // Keeps focus in the input while an option is clicked.
                onMouseDown={(event) => event.preventDefault()}
                className="max-h-60 w-full overflow-auto rounded-md border border-zinc-300 bg-white py-1 shadow-lg"
            >
                {list?.map((option, index) => (
                    // The input keeps focus and handles the keys for every option.
                    // oxlint-disable-next-line jsx-a11y/click-events-have-key-events
                    <div
                        key={optionId(option)}
                        id={optionId(option)}
                        // An `<option>` only works inside a select or datalist.
                        // oxlint-disable-next-line jsx-a11y/prefer-tag-over-role
                        role="option"
                        tabIndex={-1}
                        aria-selected={index === active}
                        // Not on enter: a list appearing under a resting pointer would take the highlight.
                        onMouseMove={() => setActive(index)}
                        onClick={() => onPick(option)}
                        className={`flex cursor-pointer items-center gap-2 px-3 py-2 text-sm ${index === active ? 'bg-zinc-100' : ''}`}
                    >
                        <span className="grow">{option.title}</span>
                        <span className="sr-only">, </span>
                        <span className="text-xs text-zinc-500">{option.kind}</span>
                        {option.status && option.status !== 'published' && (
                            <>
                                <span className="sr-only">, </span>
                                <StatusBadge status={option.status} />
                            </>
                        )}
                    </div>
                ))}
            </div>
        </fieldset>
    );
}

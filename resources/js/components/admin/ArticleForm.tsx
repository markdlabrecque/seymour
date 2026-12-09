import type { InertiaFormProps } from '@inertiajs/react';
import type { JSONContent } from '@tiptap/core';
import type { FormEvent } from 'react';

import RichTextEditor from '@/components/rich-text/RichTextEditor';

export interface ArticleFields {
    title: string;
    slug: string;
    body: JSONContent;
}

export type ArticleFormState = InertiaFormProps<ArticleFields>;

interface Props {
    form: ArticleFormState;
    action: { method: 'post' | 'put'; url: string };
    submitLabel: string;
    slugLocked?: boolean;
}

const field =
    'block w-full min-w-0 rounded-md border border-zinc-300 bg-white px-3 py-2 text-base shadow-xs focus:border-zinc-900 focus:outline-2 focus:outline-zinc-900/20 aria-invalid:border-red-600 disabled:bg-zinc-100 disabled:text-zinc-500';

export default function ArticleForm({ form, action, submitLabel, slugLocked = false }: Props) {
    const errors: Record<string, string | undefined> = form.errors;
    const bodyError = Object.entries(errors).find(([key]) => key === 'body' || key.startsWith('body.'))?.[1];

    function submit(event: FormEvent) {
        event.preventDefault();
        const sent = form.data;

        form.submit(action.method, action.url, {
            preserveScroll: true,
            // The server trims the title and lowercases the slug, so its copy is the new baseline.
            // Anything typed while the save was in flight stays unsaved...
            onSuccess: (page) => {
                const stored = page.props['article'] as Partial<ArticleFields> | undefined;
                if (action.method !== 'put' || !stored) return;

                const saved = { title: stored.title ?? sent.title, slug: stored.slug ?? sent.slug, body: sent.body };
                form.setData((current) => ({
                    ...current,
                    title: current.title === sent.title ? saved.title : current.title,
                    slug: current.slug === sent.slug ? saved.slug : current.slug,
                }));
                form.setDefaults(saved);
            },
        });
    }

    return (
        <form onSubmit={submit} noValidate className="space-y-6">
            <div>
                <label htmlFor="title" className="block text-sm font-medium">
                    Title
                </label>
                <input
                    id="title"
                    type="text"
                    value={form.data.title}
                    onChange={(event) => form.setData('title', event.target.value)}
                    aria-invalid={errors['title'] ? true : undefined}
                    aria-describedby={errors['title'] ? 'title-error' : undefined}
                    className={`${field} mt-1`}
                />
                {errors['title'] && (
                    <p id="title-error" className="mt-1 text-sm text-red-700">
                        {errors['title']}
                    </p>
                )}
            </div>
            <div>
                <label htmlFor="slug" className="block text-sm font-medium">
                    Slug
                </label>
                <div className="mt-1 flex items-stretch">
                    <span className="flex shrink-0 items-center rounded-l-md border border-r-0 border-zinc-300 bg-zinc-100 px-3 text-sm text-zinc-500">
                        /articles/
                    </span>
                    <input
                        id="slug"
                        type="text"
                        value={form.data.slug}
                        disabled={slugLocked}
                        onChange={(event) => form.setData('slug', event.target.value)}
                        aria-invalid={errors['slug'] ? true : undefined}
                        aria-describedby={[errors['slug'] ? 'slug-error' : '', 'slug-hint'].join(' ').trim()}
                        className={`${field} rounded-l-none`}
                    />
                </div>
                <p id="slug-hint" className="mt-1 text-sm text-zinc-500">
                    {slugLocked
                        ? 'Locked: this article has been published, so its address may already be shared.'
                        : 'Lowercase letters, numbers and hyphens. It locks when the article is first published.'}
                </p>
                {errors['slug'] && (
                    <p id="slug-error" className="mt-1 text-sm text-red-700">
                        {errors['slug']}
                    </p>
                )}
            </div>
            <RichTextEditor
                id="body"
                label="Body"
                value={form.data.body}
                onChange={(body) => form.setData('body', body)}
                onLoad={(body) => {
                    form.setData('body', body);
                    form.setDefaults({ body });
                }}
                error={bodyError}
            />
            <div className="flex items-center gap-3">
                <button
                    type="submit"
                    disabled={form.processing}
                    className="rounded-md bg-zinc-900 px-4 py-2 font-medium text-white hover:bg-zinc-700 focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-zinc-900 disabled:opacity-60"
                >
                    {form.processing ? 'Saving…' : submitLabel}
                </button>
                {form.isDirty && <span className="text-sm text-zinc-500">Unsaved changes</span>}
            </div>
        </form>
    );
}

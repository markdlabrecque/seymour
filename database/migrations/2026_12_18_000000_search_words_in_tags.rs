use laravel::db::Transaction;

/// The text search parser skips whatever looks like a tag, so a word written as `<details>` was
/// neither indexed nor searched for. As in `add_text_search`, the functions name only built-ins
/// and `public` objects.
pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    // The text as the parser is given it: `<`, `>` and the slash beside one become U+0004, U+0005
    // and U+0006, which separate words. Left in place, the slash would make `</details>` the file
    // path `/details`. Each stands for one character, so `search_extract` can put them back, and
    // the text's own U+0002 to U+0006 are dropped first so that they can't be mistaken for these.
    tx.query(
        "create or replace function public.search_words(words text) returns text
         language sql immutable parallel safe
         return translate(
             replace(
                 replace(
                     translate(words, chr(2) || chr(3) || chr(4) || chr(5) || chr(6), ''),
                     '</', chr(4) || chr(6)
                 ),
                 '/>', chr(6) || chr(5)
             ),
             '<>', chr(4) || chr(5)
         )",
    )
    .statement()
    .await?;
    tx.query(
        "create or replace function public.search_vector(words text) returns tsvector
         language sql immutable parallel safe
         return to_tsvector(public.search_config(), public.search_words(words))",
    )
    .statement()
    .await?;
    tx.query(
        "create or replace function public.search_query(terms text) returns tsquery
         language sql immutable parallel safe
         return plainto_tsquery(public.search_config(), public.search_words(terms))",
    )
    .statement()
    .await?;

    // A new expression is computed for the rows already there, and their indexes are rebuilt.
    tx.query(
        "alter table articles alter column search set expression as (
             setweight(public.search_vector(title), 'A')
             || setweight(public.search_vector(coalesce(summary, '')), 'B')
             || setweight(public.search_vector(public.rich_text_plain(body)), 'C')
         )",
    )
    .statement()
    .await?;
    tx.query(
        "alter table pages alter column search set expression as (
             setweight(public.search_vector(title), 'A')
             || setweight(public.search_vector(public.rich_text_plain(body)), 'C')
         )",
    )
    .statement()
    .await?;

    tx.query(
        "create or replace function public.search_document(kind text, entry bigint, own tsvector) returns tsvector
         language sql stable parallel safe
         return own || setweight(public.search_vector(public.row_text(kind, entry)), 'C')",
    )
    .statement()
    .await?;

    // The words around a match outside the title, with each matched word between U+0002 and U+0003,
    // or null when nothing there matches. Any word of the search is marked, since the extract may
    // hold only some of them.
    tx.query(
        "create or replace function public.search_extract(kind text, entry bigint, terms text) returns text
         language sql stable parallel safe
         return (
             select case when strpos(found.headline, chr(2)) > 0
                 then translate(found.headline, chr(4) || chr(5) || chr(6), '<>/') end
             from (
                 select ts_headline(
                     public.search_config(),
                     public.search_words(
                         concat_ws(' ', e.summary, public.rich_text_plain(e.body), public.row_text(kind, entry))
                     ),
                     replace(public.search_query(terms)::text, ' & ', ' | ')::tsquery,
                     'MaxFragments=1, MaxWords=24, MinWords=12, StartSel=' || chr(2) || ', StopSel=' || chr(3)
                 ) as headline
                 from (
                     select summary, body from public.articles where kind = 'articles' and id = entry
                     union all
                     select null, body from public.pages where kind = 'pages' and id = entry
                 ) as e
             ) as found
         )",
    )
    .statement()
    .await?;

    Ok(())
}

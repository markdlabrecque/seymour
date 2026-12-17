use laravel::db::Transaction;

/// Weights rank a match in the title above the summary, and both above the body, its captions and
/// its rows. Every function below names only built-ins and `public` objects, because `pg_dump`
/// restores with an empty `search_path`.
pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    // The one place the text search configuration is named.
    tx.query(
        "create or replace function public.search_config() returns regconfig
         language sql immutable parallel safe
         return 'pg_catalog.english'::regconfig"
    )
    .statement()
    .await?;

    // Text nodes of one block are joined with nothing between them, so a word that is only partly
    // bold stays one word.
    tx.query(
        "create or replace function public.rich_text_plain(body jsonb) returns text
         language sql immutable parallel safe
         return (
             select coalesce(string_agg(
                 case when node ->> 'type' = 'image' then node -> 'attrs' ->> 'caption'
                 else (select string_agg(coalesce(inline ->> 'text', ' '), '' order by i)
                       from jsonb_array_elements(node -> 'content') with ordinality as c(inline, i))
                 end, ' ' order by n), '')
             from jsonb_path_query(body, 'strict $.** ? (@.type == \"image\" || @.content[*].type == \"text\")')
                 with ordinality as b(node, n)
         )"
    )
    .statement()
    .await?;

    tx.query(
        "alter table articles add column search tsvector not null generated always as (
             setweight(to_tsvector(public.search_config(), title), 'A')
             || setweight(to_tsvector(public.search_config(), coalesce(summary, '')), 'B')
             || setweight(to_tsvector(public.search_config(), public.rich_text_plain(body)), 'C')
         ) stored"
    )
    .statement()
    .await?;
    tx.query(
        "alter table pages add column search tsvector not null generated always as (
             setweight(to_tsvector(public.search_config(), title), 'A')
             || setweight(to_tsvector(public.search_config(), public.rich_text_plain(body)), 'C')
         ) stored"
    )
    .statement()
    .await?;
    tx.query("create index articles_search_index on articles using gin (search)")
        .statement()
        .await?;
    tx.query("create index pages_search_index on pages using gin (search)")
        .statement()
        .await?;

    // Rows live in a table per type, so what is searched along with an entry is picked by `kind`,
    // the type's table name.
    tx.query(
        "create or replace function public.row_text(kind text, entry bigint) returns text
         language sql stable parallel safe
         return (
             select coalesce(string_agg(r.text, ' ' order by r.position), '')
             from (
                 select text, position from public.article_image_texts where kind = 'articles' and article_id = entry
                 union all
                 select text, position from public.page_image_texts where kind = 'pages' and page_id = entry
             ) as r
         )"
    )
    .statement()
    .await?;

    // Rows are joined to the entry's own words before matching, so a search whose words are split
    // between the body and a row still finds the entry.
    tx.query(
        "create or replace function public.search_document(kind text, entry bigint, own tsvector) returns tsvector
         language sql stable parallel safe
         return own || setweight(to_tsvector(public.search_config(), public.row_text(kind, entry)), 'C')"
    )
    .statement()
    .await?;

    // The words around a match outside the title, with each matched word between U+0002 and U+0003,
    // or null when nothing there matches. `<` and `>` are hidden from the parser, which would
    // otherwise drop what looks like a tag. Any word of the search is marked, since the extract may
    // hold only some of them.
    tx.query(
        "create or replace function public.search_extract(kind text, entry bigint, terms text) returns text
         language sql stable parallel safe
         return (
             select case when strpos(found.headline, chr(2)) > 0
                 then translate(found.headline, chr(4) || chr(5), '<>') end
             from (
                 select ts_headline(
                     public.search_config(),
                     translate(
                         concat_ws(' ', e.summary, public.rich_text_plain(e.body), public.row_text(kind, entry)),
                         '<>' || chr(2) || chr(3) || chr(4) || chr(5),
                         chr(4) || chr(5)
                     ),
                     replace(plainto_tsquery(public.search_config(), terms)::text, ' & ', ' | ')::tsquery,
                     'MaxFragments=1, MaxWords=24, MinWords=12, StartSel=' || chr(2) || ', StopSel=' || chr(3)
                 ) as headline
                 from (
                     select summary, body from public.articles where kind = 'articles' and id = entry
                     union all
                     select null, body from public.pages where kind = 'pages' and id = entry
                 ) as e
             ) as found
         )"
    )
    .statement()
    .await?;

    Ok(())
}

/** A run of an extract, marked where it is a word that was searched for. */
export interface Segment {
    text: string;
    marked: boolean;
}

/** The words of a search result, drawn as text so that none of it is ever read as HTML. */
export default function Extract({ segments }: { segments: Segment[] }) {
    return segments.map((segment, index) =>
        segment.marked ? (
            // The segments of one extract never move.
            <mark key={index} className="bg-yellow-200 text-inherit">
                {segment.text}
            </mark>
        ) : (
            segment.text
        ),
    );
}

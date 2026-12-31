import PageContent, { type PageProps } from '@/components/PageContent';
import SiteLayout from '@/layouts/SiteLayout';

export default function Show(page: PageProps) {
    return (
        <SiteLayout>
            <PageContent {...page} />
        </SiteLayout>
    );
}

use laravel::model::model;

/// One row of a page's images and text: an image from the media library, plain text, or both.
#[model]
pub struct PageImageText {
    pub id: u64,
    pub page_id: u64,
    pub image_id: Option<u64>,
    pub text: Option<String>,
    pub position: u64,
}

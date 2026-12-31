mod handle_inertia_requests;
mod input;
mod signed_out;

use laravel::http::{Next, middleware};
use laravel::prelude::*;

pub use handle_inertia_requests::HandleInertiaRequests;
pub use input::trim_strings;
pub use signed_out::reject_signed_out_writes;

#[middleware]
pub async fn example_middleware(request: Request, next: Next) -> Response {
    next.run(request).await
}

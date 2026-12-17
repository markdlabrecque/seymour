use laravel::http::{Next, middleware};
use laravel::prelude::*;

/// Answers a signed-out Inertia write with 401, where `Authenticate` would redirect it.
///
/// Inertia follows a redirect and swaps in the sign-in page, which takes the form and everything
/// typed in it along. Page views still go on to `Authenticate`, and so to sign-in.
#[middleware]
pub async fn reject_signed_out_writes(request: Request, next: Next) -> laravel::Result<Response> {
    let is_write = !matches!(request.method().as_str(), "GET" | "HEAD");

    if is_write && request.header("x-inertia").is_some() && !request.authenticated().await? {
        laravel::abort!(401);
    }

    Ok(next.run(request).await)
}

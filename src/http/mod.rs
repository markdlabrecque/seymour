#[expect(
    clippy::missing_errors_doc,
    reason = "a handler's errors become HTTP responses, which its route and tests describe"
)]
pub mod handlers;
pub mod middleware;

//! Carries the visitor's IP address from the request into validation rules, which do not see the
//! request itself.

use std::net::IpAddr;

use ::laravel::http::{Middleware, Next, Request, Response};

const KEY: &str = "laravel_captcha.remote_ip";

/// Global middleware that stores the client IP (after trusted proxies resolved it) as a hidden
/// context value for the current request.
#[derive(Debug, Clone, Copy, Default)]
pub struct RememberClientIp;

impl Middleware for RememberClientIp {
    async fn handle(&self, request: Request, next: Next) -> ::laravel::Result<Response> {
        remember(request.ip());

        Ok(next.run(request).await)
    }
}

/// Store the visitor's IP for the current request.
pub fn remember(ip: IpAddr) {
    ::laravel::context::add_hidden(KEY, ip.to_string());
}

/// The visitor's IP, when [`remember`] ran for the current request.
pub fn recall() -> Option<IpAddr> {
    ::laravel::context::get_hidden::<String>(KEY)?.parse().ok()
}

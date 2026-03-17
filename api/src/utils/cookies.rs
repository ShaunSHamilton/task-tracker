use axum::http::HeaderValue;

pub const REFRESH_TOKEN_COOKIE: &str = "refresh_token";
pub const OAUTH_STATE_COOKIE: &str = "oauth_state";

pub const REFRESH_TOKEN_TTL_SECS: i64 = 7 * 24 * 60 * 60; // 7 days
pub const OAUTH_STATE_TTL_SECS: i64 = 10 * 60; // 10 minutes

pub fn set_refresh_token(token: &str, secure: bool) -> HeaderValue {
    build_cookie(
        REFRESH_TOKEN_COOKIE,
        token,
        "/auth",
        secure,
        REFRESH_TOKEN_TTL_SECS,
    )
}

pub fn clear_refresh_token(secure: bool) -> HeaderValue {
    build_cookie(REFRESH_TOKEN_COOKIE, "", "/auth", secure, 0)
}

pub fn set_oauth_state(state: &str, secure: bool) -> HeaderValue {
    build_cookie(
        OAUTH_STATE_COOKIE,
        state,
        "/auth/oauth",
        secure,
        OAUTH_STATE_TTL_SECS,
    )
}

pub fn get_cookie(cookie_header: &str, name: &str) -> Option<String> {
    cookie_header.split(';').find_map(|part| {
        let part = part.trim();
        let prefix = format!("{}=", name);
        part.strip_prefix(&prefix).map(str::to_string)
    })
}

fn build_cookie(name: &str, value: &str, path: &str, secure: bool, max_age: i64) -> HeaderValue {
    let secure_flag = if secure { "; Secure" } else { "" };
    let cookie = format!(
        "{}={}; HttpOnly{}; SameSite=Lax; Path={}; Max-Age={}",
        name, value, secure_flag, path, max_age
    );
    HeaderValue::from_str(&cookie).expect("valid cookie header")
}

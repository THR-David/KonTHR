use axum::{
    extract::{Request, State},
    http::{header, HeaderValue, StatusCode},
    middleware::Next,
    response::{IntoResponse, Response},
    Json,
};
use hmac::{Hmac, Mac};
use serde::{Deserialize, Serialize};
use sha2::Sha256;

type HmacSha256 = Hmac<Sha256>;

const COOKIE_NAME: &str = "konthr_session";
const TOKEN_PAYLOAD: &str = "konthr_authenticated_v1";

#[derive(Clone)]
pub struct AuthConfig {
    pub password: Option<String>,
    pub secret: String,
}

impl AuthConfig {
    pub fn from_env() -> Self {
        let password = std::env::var("APP_PASSWORD")
            .ok()
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty());
        let secret = std::env::var("APP_SECRET")
            .ok()
            .filter(|s| !s.is_empty())
            .unwrap_or_else(|| {
                // Derive deterministic secret from password so sessions survive container restarts
                password
                    .as_deref()
                    .map(|p| format!("bokforing-hmac-salt-{}", p))
                    .unwrap_or_else(|| "bokforing-open-mode".to_string())
            });
        Self { password, secret }
    }

    pub fn is_enabled(&self) -> bool {
        self.password.is_some()
    }

    pub fn sign_session(&self) -> String {
        let mut mac =
            HmacSha256::new_from_slice(self.secret.as_bytes()).expect("HMAC accepts any key");
        mac.update(TOKEN_PAYLOAD.as_bytes());
        hex::encode(mac.finalize().into_bytes())
    }

    pub fn verify_cookie_header(&self, cookie_header: Option<&str>) -> bool {
        if !self.is_enabled() {
            return true;
        }
        let Some(cookies) = cookie_header else {
            return false;
        };
        let expected = self.sign_session();
        for part in cookies.split(';') {
            let trimmed = part.trim();
            if let Some(val) = trimmed.strip_prefix(&format!("{}=", COOKIE_NAME)) {
                if val.trim() == expected {
                    return true;
                }
            }
        }
        false
    }
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AuthStatus {
    pub auth_required: bool,
    pub authenticated: bool,
}

#[derive(Deserialize)]
pub struct LoginRequest {
    pub password: String,
}

pub async fn auth_status(
    State(auth): State<AuthConfig>,
    req: Request,
) -> Json<AuthStatus> {
    let cookie = req
        .headers()
        .get(header::COOKIE)
        .and_then(|v| v.to_str().ok());
    let authenticated = auth.verify_cookie_header(cookie);
    Json(AuthStatus {
        auth_required: auth.is_enabled(),
        authenticated,
    })
}

pub async fn login(
    State(auth): State<AuthConfig>,
    Json(payload): Json<LoginRequest>,
) -> Response {
    let Some(ref expected) = auth.password else {
        return Json(AuthStatus {
            auth_required: false,
            authenticated: true,
        })
        .into_response();
    };

    if payload.password != *expected {
        return (StatusCode::UNAUTHORIZED, "Felaktigt lösenord").into_response();
    }

    let token = auth.sign_session();
    let cookie_val = format!(
        "{}={}; Path=/; HttpOnly; SameSite=Lax; Max-Age=2592000",
        COOKIE_NAME, token
    );
    let mut resp = Json(AuthStatus {
        auth_required: true,
        authenticated: true,
    })
    .into_response();
    if let Ok(hv) = HeaderValue::from_str(&cookie_val) {
        resp.headers_mut().insert(header::SET_COOKIE, hv);
    }
    resp
}

pub async fn logout() -> Response {
    let mut resp = Json(AuthStatus {
        auth_required: true,
        authenticated: false,
    })
    .into_response();
    if let Ok(hv) = HeaderValue::from_str(&format!(
        "{}=; Path=/; HttpOnly; SameSite=Lax; Max-Age=0",
        COOKIE_NAME
    )) {
        resp.headers_mut().insert(header::SET_COOKIE, hv);
    }
    resp
}

pub async fn require_auth_middleware(
    State(auth): State<AuthConfig>,
    req: Request,
    next: Next,
) -> Response {
    if !auth.is_enabled() {
        return next.run(req).await;
    }

    let path = req.uri().path();
    if !path.starts_with("/api/")
        || path == "/api/health"
        || path.starts_with("/api/auth/")
    {
        return next.run(req).await;
    }

    let cookie = req
        .headers()
        .get(header::COOKIE)
        .and_then(|v| v.to_str().ok());

    if auth.verify_cookie_header(cookie) {
        next.run(req).await
    } else {
        (StatusCode::UNAUTHORIZED, "Inloggning krävs").into_response()
    }
}

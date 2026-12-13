use aidoku::{
	AidokuError, Result,
	alloc::{String, string::ToString},
	imports::{
		defaults::{DefaultValue, defaults_get, defaults_get_json, defaults_set},
		net::{Request, Response},
		std::{current_date, sleep},
	},
	prelude::*,
};

use crate::{
	context::Context,
	endpoints::Url,
	json::ResponseJsonExt,
	models::responses::{LocalStorageWrapper, TokenResponse, UserResponse},
	settings::get_api_url,
};

const TOKEN_KEY: &str = "login";
const AUTH_KEY: &str = "login.ls.auth";
const USER_ID_KEY: &str = "user_id";
/// Our own copy of a refreshed token, so a refresh never overwrites what the
/// app's login stored. Cleared on every login/logout (see `clear_refreshed_token`).
const REFRESHED_KEY: &str = "libgroup.refreshed_token";
const TOKEN_CLIENT_KEY: &str = "libgroup.refreshed_client_id";

pub const USER_AGENT: &str = "Mozilla/5.0 (iPhone; CPU iPhone OS 18_0 like Mac OS X) AppleWebKit/605.1.15 (KHTML, like Gecko) Version/18.0 Mobile/15E148 Safari/604.1";

const REFRESH_PATH: &str = "/api/auth/oauth/token";
const APP_CLIENT_ID: &str = "3";
const WEB_CLIENT_ID: &str = "1";
const ACCEPT_JSON: &str = "application/json";
/// Refresh this many seconds before the token actually expires.
const EXPIRY_MARGIN: i64 = 120;
/// Never block longer than this on a 429.
const MAX_RETRY_WAIT: i32 = 15;
const REDIRECT_URI: &str = "ru.libapp.oauth://type/callback";
const GRANT_TYPE_REFRESH: &str = "refresh_token";

const HEADER_AUTH: &str = "Authorization";
const HEADER_CONTENT_TYPE: &str = "Content-Type";
const CONTENT_TYPE_FORM: &str = "application/x-www-form-urlencoded";
const AUTH_SCHEME: &str = "Bearer";

pub trait AuthRequest {
	fn authed(self, ctx: &Context) -> Result<Response>;
}

/// Adds the headers every API request needs. `Accept: application/json` makes
/// the Laravel API answer errors (401, 404, 429) as JSON with the right status
/// instead of an HTML page or a 302 redirect to `/api`.
fn with_api_headers(req: Request, ctx: &Context) -> Request {
	req.header("Accept", ACCEPT_JSON)
		.header("Origin", &ctx.base_url)
		.header("Referer", &ctx.api_url)
		.header("Site-Id", &ctx.site_id.to_string())
		.header("User-Agent", USER_AGENT)
}

fn with_auth(req: Request, token: &TokenResponse) -> Request {
	match &token.access_token {
		Some(access_token) => {
			let scheme = token.token_type.as_deref().unwrap_or(AUTH_SCHEME);
			req.header(HEADER_AUTH, &format!("{scheme} {access_token}"))
		}
		None => req,
	}
}

/// Seconds to wait after a 429, taken from `Retry-After` and capped.
fn retry_after_seconds(response: &Response) -> i32 {
	response
		.get_header("Retry-After")
		.and_then(|v| v.trim().parse::<i32>().ok())
		.unwrap_or(5)
		.clamp(1, MAX_RETRY_WAIT)
}

impl AuthRequest for Request {
	fn authed(self, ctx: &Context) -> Result<Response> {
		let mut token = get_token().ok();

		// The API treats an expired token as a guest on most endpoints (a hentai
		// chapter then answers 404, not 401), so refresh before it expires.
		if token.as_ref().is_some_and(is_expired) && refresh_token(ctx).is_ok() {
			token = get_token().ok();
		}

		let mut req = with_api_headers(self, ctx);
		if let Some(token) = &token {
			req = with_auth(req, token);
		}
		let mut response = req.send()?;

		// Token rejected: refresh and retry once
		if response.status_code() == 401
			&& token.is_some()
			&& refresh_token(ctx).is_ok()
			&& let Ok(new_token) = get_token()
		{
			response =
				with_auth(with_api_headers(response.into_request(), ctx), &new_token).send()?;
		}

		// Rate limited: wait as the server asks and retry once
		if response.status_code() == 429 {
			sleep(retry_after_seconds(&response));
			let mut req = with_api_headers(response.into_request(), ctx);
			if let Ok(token) = get_token() {
				req = with_auth(req, &token);
			}
			response = req.send()?;
		}

		Ok(response)
	}
}

/// Retrieves the stored authentication token from defaults.
fn get_token() -> Result<TokenResponse> {
	Ok(get_token_with_client()?.0)
}

/// Returns the token and the OAuth client it was issued to. A token copied from
/// the website's localStorage belongs to the web client (`1`); refreshing it as
/// the mobile app (`3`) fails, which used to leave the source with a dead token.
fn get_token_with_client() -> Result<(TokenResponse, String)> {
	if let Ok(token) = defaults_get_json::<TokenResponse>(REFRESHED_KEY)
		&& token.access_token.is_some()
		&& let Some(client) = defaults_get::<String>(TOKEN_CLIENT_KEY).filter(|c| !c.is_empty())
	{
		return Ok((token, client));
	}
	if let Ok(token) = defaults_get_json::<TokenResponse>(TOKEN_KEY)
		&& token.access_token.is_some()
	{
		return Ok((token, APP_CLIENT_ID.into()));
	}
	if let Ok(wrapper) = defaults_get_json::<LocalStorageWrapper>(AUTH_KEY)
		&& wrapper.token.access_token.is_some()
	{
		return Ok((wrapper.token, WEB_CLIENT_ID.into()));
	}
	bail!("No token")
}

fn is_expired(token: &TokenResponse) -> bool {
	match (token.timestamp, token.expires_in) {
		(Some(issued_ms), Some(expires_in)) if issued_ms > 0 && expires_in > 0 => {
			let expires_at = issued_ms / 1000 + expires_in - EXPIRY_MARGIN;
			current_date() >= expires_at
		}
		_ => false,
	}
}

pub fn is_authorized() -> bool {
	get_token().is_ok()
}

/// Retrieves the stored user ID from defaults.
/// If no user ID is stored but we have a valid token, fetches and stores it automatically.
pub fn get_user_id(ctx: &Context) -> Option<i32> {
	if let Some(id) = defaults_get::<i32>(USER_ID_KEY).filter(|&id| id != 0) {
		return Some(id);
	}

	if get_token().is_ok() && fetch_and_store_user_id(ctx).is_ok() {
		defaults_get::<i32>(USER_ID_KEY).filter(|&id| id != 0)
	} else {
		None
	}
}

/// Clears the stored user ID (called when token changes)
pub fn clear_user_id() {
	defaults_set(USER_ID_KEY, DefaultValue::Null);
}

/// Forgets a token we refreshed ourselves (called on login/logout).
pub fn clear_refreshed_token() {
	defaults_set(REFRESHED_KEY, DefaultValue::Null);
	defaults_set(TOKEN_CLIENT_KEY, DefaultValue::Null);
}

/// Stores the authentication token JSON string into defaults.
#[allow(dead_code)]
fn set_token(token_json: String) {
	defaults_set(TOKEN_KEY, DefaultValue::String(token_json));
}

/// Fetches user ID from API and stores it.
fn fetch_and_store_user_id(ctx: &Context) -> Result<()> {
	let user_response = Request::get(Url::auth_me(&get_api_url()))?
		.authed(ctx)?
		.parse_json::<UserResponse>()?;

	defaults_set(USER_ID_KEY, DefaultValue::Int(user_response.data.id));
	Ok(())
}

/// Attempts to refresh the authentication token using the stored refresh token.
fn refresh_token(ctx: &Context) -> Result<()> {
	let (current, client_id) = get_token_with_client()?;
	let refresh_token = current
		.refresh_token
		.ok_or_else(|| AidokuError::Message("No refresh token".into()))?;

	let body = if client_id == WEB_CLIENT_ID {
		format!(
			"grant_type={GRANT_TYPE_REFRESH}&client_id={client_id}&refresh_token={refresh_token}&scope="
		)
	} else {
		format!(
			"grant_type={GRANT_TYPE_REFRESH}&client_id={client_id}&refresh_token={refresh_token}&redirect_uri={REDIRECT_URI}",
		)
	};

	let response = with_api_headers(
		Request::post(format!("{}{REFRESH_PATH}", get_api_url()))?,
		ctx,
	)
	.header(HEADER_CONTENT_TYPE, CONTENT_TYPE_FORM)
	.body(body)
	.send()?;

	if response.status_code() != 200 {
		bail!("Token refresh failed: HTTP {}", response.status_code());
	}

	let mut token: TokenResponse = serde_json::from_slice(&response.get_data()?)
		.map_err(|_| AidokuError::Message("Token refresh: bad response".into()))?;
	if token.access_token.is_none() {
		bail!("Token refresh: no access token");
	}
	if token.timestamp.is_none() {
		token.timestamp = Some(current_date() * 1000);
	}
	defaults_set(
		REFRESHED_KEY,
		DefaultValue::String(serde_json::to_string(&token).unwrap_or_default()),
	);
	defaults_set(TOKEN_CLIENT_KEY, DefaultValue::String(client_id));
	Ok(())
}

#[cfg(test)]
mod test;

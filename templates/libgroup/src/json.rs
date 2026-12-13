use aidoku::{AidokuError, Result, alloc::String, imports::net::Response, prelude::*};
use serde::de::DeserializeOwned;

pub trait ResponseJsonExt {
	fn parse_json<T: DeserializeOwned>(self) -> Result<T>;
}

/// A readable message for an HTTP error the API answered with.
fn status_message(status: i32) -> Option<&'static str> {
	match status {
		401 => Some("Нужно войти заново: Настройки источника → Аккаунт."),
		403 => Some(
			"Сайт закрыл доступ (403). Попробуйте другой «Домен API» в настройках источника или VPN.",
		),
		429 => {
			Some("Слишком много запросов к сайту (429). Подождите минуту и нажмите «Повторить».")
		}
		500..=599 => Some("Сайт временно не отвечает. Попробуйте позже."),
		_ => None,
	}
}

impl ResponseJsonExt for Response {
	fn parse_json<T: DeserializeOwned>(self) -> Result<T> {
		let status = self.status_code();
		let bytes = self.get_data()?;
		serde_json::from_slice::<T>(&bytes).map_err(|e| {
			if let Some(msg) = status_message(status) {
				return AidokuError::message(msg);
			}
			let col = e.column();
			let start = col.saturating_sub(150);
			let context: String = core::str::from_utf8(&bytes)
				.unwrap_or("<non-utf8>")
				.chars()
				.skip(start)
				.take(300)
				.collect();
			AidokuError::message(format!(
				"HTTP {status}, JSON error at col {col} (body {} bytes): {e} | context: ...{context}...",
				bytes.len()
			))
		})
	}
}

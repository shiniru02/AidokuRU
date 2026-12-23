//! Automatic switching between mirrors of one site.
//!
//! A source keeps reading its domain from the user's setting. When a call
//! fails, [`Mirrors::run`] checks whether that domain is reachable at all; if
//! it is not, the first mirror that answers is remembered and the call is
//! repeated there. The remembered mirror is tied to the setting value it was
//! chosen for, so picking a domain by hand in the settings always wins.
#![no_std]
extern crate alloc;

use aidoku::Result;
use aidoku::alloc::{String, format};
use aidoku::imports::defaults::{DefaultValue, defaults_get, defaults_set};
use aidoku::imports::net::Request;

/// Seconds a health check may take before the domain counts as dead.
const PROBE_TIMEOUT: f64 = 8.0;

pub struct Mirrors {
	/// Settings key holding the user's chosen domain.
	pub setting_key: &'static str,
	/// Domain used when the setting is empty.
	pub default: &'static str,
	/// Every domain of the site, best first, without trailing slashes.
	pub list: &'static [&'static str],
}

fn trim(url: &str) -> &str {
	url.trim_end_matches('/')
}

impl Mirrors {
	fn active_key(&self) -> String {
		format!("{}.active", self.setting_key)
	}

	/// The domain chosen in the settings.
	pub fn selected(&self) -> String {
		let value = defaults_get::<String>(self.setting_key).unwrap_or_default();
		let value = trim(&value);
		if value.is_empty() {
			self.default.into()
		} else {
			value.into()
		}
	}

	/// The domain to use now: a remembered working mirror, else the selected one.
	pub fn current(&self) -> String {
		let selected = self.selected();
		if let Some(stored) = defaults_get::<String>(&self.active_key())
			&& let Some((for_selected, mirror)) = stored.split_once('\n')
			&& for_selected == selected
			&& self.list.iter().any(|m| trim(m) == mirror)
		{
			return mirror.into();
		}
		selected
	}

	fn remember(&self, mirror: &str) {
		let selected = self.selected();
		let value = if mirror == selected {
			DefaultValue::Null
		} else {
			DefaultValue::String(format!("{selected}\n{mirror}"))
		};
		defaults_set(&self.active_key(), value);
	}

	/// Switches to a working mirror if the current domain does not answer.
	/// `probe` builds a cheap request for a domain; a 2xx/3xx answer counts as alive.
	/// Returns true when the domain changed.
	pub fn failover(&self, probe: impl Fn(&str) -> Result<Request>) -> bool {
		let current = self.current();
		if alive(&probe, &current) {
			return false;
		}
		let selected = self.selected();
		let candidates = core::iter::once(selected.as_str())
			.chain(self.list.iter().map(|m| trim(m)))
			.filter(|m| *m != current);
		let mut tried: alloc::vec::Vec<&str> = alloc::vec::Vec::new();
		for mirror in candidates {
			if tried.contains(&mirror) {
				continue;
			}
			tried.push(mirror);
			if alive(&probe, mirror) {
				self.remember(mirror);
				return true;
			}
		}
		false
	}

	/// Runs `op`; if it fails and the domain turns out to be down, switches to a
	/// working mirror and runs `op` once more.
	pub fn run<T>(
		&self,
		probe: impl Fn(&str) -> Result<Request>,
		op: impl Fn() -> Result<T>,
	) -> Result<T> {
		match op() {
			Ok(value) => Ok(value),
			Err(err) => {
				if self.list.len() > 1 && self.failover(probe) {
					op()
				} else {
					Err(err)
				}
			}
		}
	}
}

fn alive(probe: &impl Fn(&str) -> Result<Request>, base: &str) -> bool {
	let Ok(req) = probe(base) else {
		return false;
	};
	match req.timeout(PROBE_TIMEOUT).send() {
		// DDoS-Guard / Cloudflare challenges answer 403/503 and count as dead.
		Ok(resp) => (200..400).contains(&resp.status_code()),
		Err(_) => false,
	}
}

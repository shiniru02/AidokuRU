use aidoku::{alloc::String, imports::defaults::defaults_get};
use core::sync::atomic::{AtomicU8, Ordering};
use mirrors::Mirrors;

const BASE_URL_KEY: &str = "baseUrl";

const API_URL_KEY: &str = "apiUrl";
const IMAGE_SERVER_KEY: &str = "imageServerUrl";
const COVER_QUALITY_KEY: &str = "coverQuality";

const DEFAULT_API_URL: &str = "https://api.imglib.info";
const DEFAULT_IMAGE_SERVER: &str = "compress";
const DEFAULT_COVER_QUALITY: &str = "default";

/// Get the base URL
pub fn get_base_url() -> String {
	defaults_get::<String>(BASE_URL_KEY).unwrap_or_default()
}

static SITE_ID: AtomicU8 = AtomicU8::new(0);

/// Remember which Lib site this source is, so the right API mirrors are used.
pub fn set_site_id(site_id: u8) {
	SITE_ID.store(site_id, Ordering::Relaxed);
}

/// Every API host that serves the given site, as listed in its settings.
fn api_hosts(site_id: u8) -> &'static [&'static str] {
	match site_id {
		1 => &[
			"https://api.cdnlibs.org",
			"https://api2.mangalib.me",
			"https://hapi.hentaicdn.org",
			"https://api.imglib.info",
		],
		3 => &["https://api.cdnlibs.org", "https://api.imglib.info"],
		_ => &[
			"https://api.cdnlibs.org",
			"https://hapi.hentaicdn.org",
			"https://api.imglib.info",
		],
	}
}

/// API mirrors: the chosen host, switched automatically when it stops answering.
pub fn api_mirrors() -> Mirrors {
	Mirrors {
		setting_key: API_URL_KEY,
		default: DEFAULT_API_URL,
		list: api_hosts(SITE_ID.load(Ordering::Relaxed)),
	}
}

/// Get the API base URL
pub fn get_api_url() -> String {
	api_mirrors().current()
}

/// Get the image server base URL
pub fn get_image_server_url() -> String {
	defaults_get::<String>(IMAGE_SERVER_KEY).unwrap_or_else(|| DEFAULT_IMAGE_SERVER.into())
}

/// Get the cover quality setting
pub fn get_cover_quality_url() -> String {
	defaults_get::<String>(COVER_QUALITY_KEY).unwrap_or_else(|| DEFAULT_COVER_QUALITY.into())
}

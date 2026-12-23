#![no_std]
use aidoku::{
	AlternateCoverProvider, Chapter, FilterValue, Home, HomeLayout, ImageRequestProvider, Listing,
	ListingProvider, Manga, MangaPageResult, MigrationHandler, NotificationHandler, Page,
	PageContext, Result, Source,
	alloc::{String, Vec, borrow::Cow, format, string::ToString},
	imports::net::Request,
};

mod auth;
mod cdn;
mod chapters;
mod context;
mod converters;
mod endpoints;
mod filters;
mod home;
mod imp;
mod json;
mod models;
mod settings;

pub use imp::Impl;

pub struct Params {
	pub site_id: Cow<'static, u8>,
}

pub struct LibGroup<T: Impl> {
	inner: T,
	params: Params,
}

impl<T: Impl> LibGroup<T> {
	/// Runs `op`; if the API host is down, switches to a working mirror and retries.
	fn with_failover<R>(&self, op: impl Fn() -> Result<R>) -> Result<R> {
		let site_id = *self.params.site_id;
		settings::api_mirrors().run(
			|api| {
				Ok(Request::get(format!("{api}/api/constants?fields[]=imageServers"))?
					.header("Accept", "application/json")
					.header("Site-Id", &site_id.to_string())
					.header("User-Agent", auth::USER_AGENT))
			},
			op,
		)
	}
}

impl<T: Impl> Source for LibGroup<T> {
	fn new() -> Self {
		let inner = T::new();
		let params = inner.params();
		settings::set_site_id(*params.site_id);
		Self { inner, params }
	}

	fn get_search_manga_list(
		&self,
		query: Option<String>,
		page: i32,
		filters: Vec<FilterValue>,
	) -> Result<MangaPageResult> {
		self.with_failover(|| {
			self.inner
				.get_search_manga_list(&self.params, query.clone(), page, filters.clone())
		})
	}

	fn get_manga_update(
		&self,
		manga: Manga,
		needs_details: bool,
		needs_chapters: bool,
	) -> Result<Manga> {
		self.with_failover(|| {
			self.inner
				.get_manga_update(&self.params, manga.clone(), needs_details, needs_chapters)
		})
	}

	fn get_page_list(&self, manga: Manga, chapter: Chapter) -> Result<Vec<Page>> {
		self.with_failover(|| {
			self.inner
				.get_page_list(&self.params, manga.clone(), chapter.clone())
		})
	}
}

impl<T: Impl> ListingProvider for LibGroup<T> {
	fn get_manga_list(&self, listing: Listing, page: i32) -> Result<MangaPageResult> {
		self.with_failover(|| self.inner.get_manga_list(&self.params, listing.clone(), page))
	}
}
impl<T: Impl> Home for LibGroup<T> {
	fn get_home(&self) -> Result<HomeLayout> {
		self.with_failover(|| self.inner.get_home(&self.params))
	}
}

impl<T: Impl> ImageRequestProvider for LibGroup<T> {
	fn get_image_request(&self, url: String, context: Option<PageContext>) -> Result<Request> {
		self.inner.get_image_request(&self.params, url, context)
	}
}

impl<T: Impl> AlternateCoverProvider for LibGroup<T> {
	fn get_alternate_covers(&self, manga: Manga) -> Result<Vec<String>> {
		self.inner.get_alternate_covers(&self.params, manga)
	}
}

impl<T: Impl> MigrationHandler for LibGroup<T> {
	fn handle_manga_migration(&self, key: String) -> Result<String> {
		self.inner.handle_manga_migration(&self.params, key)
	}

	fn handle_chapter_migration(&self, manga_key: String, chapter_key: String) -> Result<String> {
		self.inner
			.handle_chapter_migration(&self.params, manga_key, chapter_key)
	}
}

impl<T: Impl> NotificationHandler for LibGroup<T> {
	fn handle_notification(&self, notification: String) {
		self.inner.handle_notification(&self.params, notification);
	}
}

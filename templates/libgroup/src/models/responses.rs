use aidoku::alloc::{String, Vec};
use serde::{Deserialize, Serialize};

use crate::models::{common::LibGroupMeta, manga::LibGroupCoverItem, user::LibGroupUser};

use super::{
	chapter::{LibGroupChapterData, LibGroupChapterListItem},
	constants::LibGroupConstantsData,
	manga::LibGroupManga,
};

#[derive(Default, Deserialize)]
#[serde(default)]
pub struct UserResponse {
	pub data: LibGroupUser,
}

#[derive(Default, Deserialize)]
#[serde(default)]
pub struct MangaListResponse {
	pub data: Vec<LibGroupManga>,
	pub meta: LibGroupMeta,
}

#[derive(Default, Deserialize)]
#[serde(default)]
pub struct MangaDetailResponse {
	pub data: LibGroupManga,
}

#[derive(Default, Deserialize)]
#[serde(default)]
pub struct ChaptersResponse {
	pub data: Vec<LibGroupChapterListItem>,
}

#[derive(Default, Deserialize)]
#[serde(default)]
pub struct ChapterResponse {
	pub data: Option<LibGroupChapterData>,
}

#[derive(Default, Deserialize)]
#[serde(default)]
pub struct MangaCoversResponse {
	pub data: Vec<LibGroupCoverItem>,
}

#[derive(Default, Deserialize)]
#[serde(default)]
pub struct ConstantsResponse {
	pub data: LibGroupConstantsData,
}

#[derive(Deserialize, Serialize)]
pub struct TokenResponse {
	pub access_token: Option<String>,
	pub refresh_token: Option<String>,
	pub expires_in: Option<i64>,
	pub token_type: Option<String>,
	/// Unix time in milliseconds when the token was issued (the website stores it
	/// in localStorage; we add it ourselves after a refresh).
	#[serde(default, skip_serializing_if = "Option::is_none")]
	pub timestamp: Option<i64>,
}

#[derive(Deserialize)]
pub struct LocalStorageWrapper {
	pub token: TokenResponse,
}

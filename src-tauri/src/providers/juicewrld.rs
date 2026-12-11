use std::time::Duration;
use reqwest::Client;
use serde::{Deserialize, Serialize};

const API_BASE: &str = "https://juicewrldapi.com/juicewrld";
const SITE_ORIGIN: &str = "https://juicewrldapi.com";

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct JuiceTrack {
    pub id: String,
    pub title: String,
    pub artist: String,
    pub album: String,
    pub era: String,
    pub category: String,
    pub length: String,
    pub path: String,
    pub stream_url: String,
    pub artwork_url: Option<String>,
    pub lyrics: Option<String>,
    pub has_synced_lyrics: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct JuiceSearchResult {
    pub total: u64,
    pub page: u32,
    pub tracks: Vec<JuiceTrack>,
}

#[derive(Deserialize)]
struct ApiEra {
    name: Option<String>,
}

#[derive(Deserialize)]
struct ApiSong {
    id: Option<u64>,
    name: Option<String>,
    path: Option<String>,
    credited_artists: Option<String>,
    album: Option<String>,
    category: Option<String>,
    era: Option<ApiEra>,
    length: Option<String>,
    image_url: Option<String>,
    lyrics: Option<String>,
    has_synced_lyrics: Option<bool>,
}

#[derive(Deserialize)]
struct ApiRadioResponse {
    id: Option<String>,
    title: Option<String>,
    path: Option<String>,
    song: Option<ApiSong>,
}

#[derive(Deserialize)]
struct ApiSongsPage {
    count: Option<u64>,
    results: Option<Vec<ApiSong>>,
}

pub fn percent_encode_component(input: &str) -> String {
    let mut out = String::with_capacity(input.len() + 16);
    for b in input.bytes() {
        match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => {
                out.push(b as char);
            }
            _ => {
                out.push_str(&format!("%{:02X}", b));
            }
        }
    }
    out
}

pub fn build_stream_url(path: &str) -> String {
    format!("{}/files/download/?path={}", API_BASE, percent_encode_component(path))
}

pub fn resolve_artwork_url(raw: Option<&str>) -> Option<String> {
    let trimmed = raw?.trim();
    if trimmed.is_empty() {
        return None;
    }
    if trimmed.starts_with("http://") || trimmed.starts_with("https://") {
        Some(trimmed.to_string())
    } else if trimmed.starts_with('/') {
        Some(format!("{}{}", SITE_ORIGIN, trimmed))
    } else {
        Some(format!("{}/{}", SITE_ORIGIN, trimmed))
    }
}

fn format_category_label(raw: &str) -> String {
    match raw.to_lowercase().as_str() {
        "released" => "Released".to_string(),
        "unreleased" => "Unreleased".to_string(),
        "unsurfaced" => "Unsurfaced".to_string(),
        "recording_session" | "recording_sessions" => "Session".to_string(),
        other if !other.is_empty() => {
            let mut chars = other.chars();
            match chars.next() {
                Some(first) => first.to_uppercase().collect::<String>() + chars.as_str(),
                None => "Track".to_string(),
            }
        }
        _ => "Track".to_string(),
    }
}

fn map_api_song(song: ApiSong, fallback_title: Option<String>, fallback_path: Option<String>) -> Option<JuiceTrack> {
    let path = song
        .path
        .filter(|p| !p.trim().is_empty())
        .or(fallback_path)
        .filter(|p| !p.trim().is_empty())?;

    let title = song
        .name
        .filter(|s| !s.trim().is_empty())
        .or(fallback_title)
        .unwrap_or_else(|| {
            path.rsplit('/')
                .next()
                .unwrap_or(&path)
                .trim_end_matches(".mp3")
                .trim_end_matches(".wav")
                .trim_end_matches(".m4a")
                .to_string()
        });

    let artist = song
        .credited_artists
        .filter(|s| !s.trim().is_empty())
        .unwrap_or_else(|| "Juice WRLD".to_string());

    let era = song
        .era
        .and_then(|e| e.name)
        .unwrap_or_default();

    let album = song
        .album
        .filter(|s| !s.trim().is_empty())
        .unwrap_or_else(|| era.clone());

    let category = format_category_label(song.category.as_deref().unwrap_or(""));
    let id = song
        .id
        .map(|n| n.to_string())
        .unwrap_or_else(|| path.clone());

    Some(JuiceTrack {
        id,
        title,
        artist,
        album,
        era,
        category,
        length: song.length.unwrap_or_default(),
        stream_url: build_stream_url(&path),
        artwork_url: resolve_artwork_url(song.image_url.as_deref()),
        lyrics: song.lyrics.filter(|s| !s.trim().is_empty()),
        has_synced_lyrics: song.has_synced_lyrics.unwrap_or(false),
        path,
    })
}

fn build_client() -> Client {
    Client::builder()
        .timeout(Duration::from_secs(12))
        .user_agent("NeonIsland/1.0")
        .build()
        .unwrap_or_else(|_| Client::new())
}

pub async fn fetch_random_track() -> Result<JuiceTrack, String> {
    let client = build_client();
    let resp = client
        .get(format!("{}/radio/random/", API_BASE))
        .send()
        .await
        .map_err(|e| format!("Juice WRLD API request failed: {}", e))?;

    if !resp.status().is_success() {
        return Err(format!("Juice WRLD API returned HTTP {}", resp.status()));
    }

    let data: ApiRadioResponse = resp
        .json()
        .await
        .map_err(|e| format!("Failed to parse radio response: {}", e))?;

    let fallback_path = data.path.or(data.id);
    if let Some(song) = data.song {
        map_api_song(song, data.title, fallback_path)
            .ok_or_else(|| "Radio returned a track without a playable audio path".to_string())
    } else if let Some(path) = fallback_path {
        let title = data.title.unwrap_or_else(|| "Juice WRLD Radio".to_string());
        Ok(JuiceTrack {
            id: path.clone(),
            title,
            artist: "Juice WRLD".to_string(),
            album: String::new(),
            era: String::new(),
            category: "Radio".to_string(),
            length: String::new(),
            stream_url: build_stream_url(&path),
            artwork_url: None,
            lyrics: None,
            has_synced_lyrics: false,
            path,
        })
    } else {
        Err("Radio endpoint returned no playable file".to_string())
    }
}

pub async fn search_tracks(
    query: String,
    category: Option<String>,
    page: Option<u32>,
) -> Result<JuiceSearchResult, String> {
    let client = build_client();
    let page_num = page.unwrap_or(1).max(1);
    let mut params: Vec<(&str, String)> = vec![
        ("page", page_num.to_string()),
        ("page_size", "24".to_string()),
    ];

    let trimmed = query.trim();
    if !trimmed.is_empty() {
        params.push(("search", trimmed.to_string()));
    }
    if let Some(cat) = category.as_deref() {
        let c = cat.trim();
        if !c.is_empty() && c != "all" {
            params.push(("category", c.to_string()));
        }
    }

    let resp = client
        .get(format!("{}/songs/", API_BASE))
        .query(&params)
        .send()
        .await
        .map_err(|e| format!("Juice WRLD API search failed: {}", e))?;

    if !resp.status().is_success() {
        return Err(format!("Juice WRLD API returned HTTP {}", resp.status()));
    }

    let data: ApiSongsPage = resp
        .json()
        .await
        .map_err(|e| format!("Failed to parse search response: {}", e))?;

    let tracks = data
        .results
        .unwrap_or_default()
        .into_iter()
        .filter_map(|s| map_api_song(s, None, None))
        .collect();

    Ok(JuiceSearchResult {
        total: data.count.unwrap_or(0),
        page: page_num,
        tracks,
    })
}

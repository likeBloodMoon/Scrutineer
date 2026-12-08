use std::collections::HashSet;

use nucleo_matcher::pattern::{CaseMatching, Normalization, Pattern};
use nucleo_matcher::{Config, Matcher, Utf32Str};

use crate::model::Track;

#[derive(Copy, Clone, Debug, Default, PartialEq, Eq)]
pub enum CarSort {
    #[default]
    Name,
    PowerDesc,
    WeightAsc,
    YearDesc,
    SkinsDesc,
}

impl CarSort {
    pub const ALL: [Self; 5] = [
        Self::Name,
        Self::PowerDesc,
        Self::WeightAsc,
        Self::YearDesc,
        Self::SkinsDesc,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Self::Name => "Name (A–Z)",
            Self::PowerDesc => "Power (High–Low)",
            Self::WeightAsc => "Weight (Light–Heavy)",
            Self::YearDesc => "Year (Newest)",
            Self::SkinsDesc => "Skins (Most)",
        }
    }
}

#[derive(Copy, Clone, Debug, Default, PartialEq, Eq)]
pub enum TrackSort {
    #[default]
    Name,
    LengthDesc,
    PitboxesDesc,
    LayoutsDesc,
}

impl TrackSort {
    pub const ALL: [Self; 4] = [
        Self::Name,
        Self::LengthDesc,
        Self::PitboxesDesc,
        Self::LayoutsDesc,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Self::Name => "Name (A–Z)",
            Self::LengthDesc => "Length (Longest)",
            Self::PitboxesDesc => "Pitboxes (Most)",
            Self::LayoutsDesc => "Layouts (Most)",
        }
    }
}

#[derive(Default)]
pub struct TrackFilter<'a> {
    pub query: &'a str,
    pub country: Option<&'a str>,
    pub favorites: Option<&'a HashSet<String>>,
    pub sort: TrackSort,
}

/// Reusable fuzzy matcher keeping scratch buffers across keystrokes.
pub struct SearchEngine {
    matcher: Matcher,
    buf: Vec<char>,
}

impl Default for SearchEngine {
    fn default() -> Self {
        Self::new()
    }
}

impl SearchEngine {
    pub fn new() -> Self {
        Self {
            matcher: Matcher::new(Config::DEFAULT),
            buf: Vec::with_capacity(256),
        }
    }

    /// Score a single item against `query` using tiered name-first ranking.
    pub fn score(&mut self, query: &str, name: &str, id: &str, search_text: &str) -> Option<u32> {
        score_query_match(
            query,
            name,
            id,
            search_text,
            &mut self.matcher,
            &mut self.buf,
        )
    }

    /// Fuzzy-rank arbitrary haystacks, best match first. Empty query keeps input order.
    pub fn rank<'s>(
        &mut self,
        query: &str,
        haystacks: impl Iterator<Item = &'s str>,
    ) -> Vec<usize> {
        let query = query.trim();
        if query.is_empty() {
            return haystacks.enumerate().map(|(i, _)| i).collect();
        }
        let pattern = Pattern::parse(query, CaseMatching::Ignore, Normalization::Smart);
        let mut scored: Vec<(usize, u32)> = Vec::new();
        for (idx, hay) in haystacks.enumerate() {
            self.buf.clear();
            if let Some(score) = pattern.score(Utf32Str::new(hay, &mut self.buf), &mut self.matcher)
            {
                scored.push((idx, score));
            }
        }
        scored.sort_unstable_by(|a, b| b.1.cmp(&a.1).then_with(|| a.0.cmp(&b.0)));
        scored.into_iter().map(|(idx, _)| idx).collect()
    }

    pub fn filter_tracks(&mut self, tracks: &[Track], filter: &TrackFilter<'_>) -> Vec<usize> {
        let query = filter.query.trim();
        let has_query = !query.is_empty();

        let mut scored: Vec<(usize, u32)> = Vec::with_capacity(tracks.len());
        for (idx, track) in tracks.iter().enumerate() {
            if let Some(favs) = filter.favorites
                && !favs.contains(&track.id)
            {
                continue;
            }
            if let Some(c) = filter.country
                && !track.country.eq_ignore_ascii_case(c)
            {
                continue;
            }
            if has_query {
                if let Some(score) = score_query_match(
                    query,
                    &track.name,
                    &track.id,
                    &track.search_text,
                    &mut self.matcher,
                    &mut self.buf,
                ) {
                    scored.push((idx, score));
                }
            } else {
                scored.push((idx, 0));
            }
        }

        if has_query {
            scored.sort_unstable_by(|a, b| b.1.cmp(&a.1).then_with(|| a.0.cmp(&b.0)));
        } else {
            sort_tracks(&mut scored, tracks, filter.sort);
        }

        scored.into_iter().map(|(idx, _)| idx).collect()
    }
}

/// Rank a candidate item against `query`, strongly preferring exact/prefix/substring matches on
/// `name` (and `id`) over metadata matches, and preventing loose scattered subsequence matches
/// across long metadata strings (e.g. `"monza"` matching `"Oyama-Cho, Sunto District Shizuoka"`).
pub fn score_query_match(
    query: &str,
    name: &str,
    id: &str,
    search_text: &str,
    matcher: &mut Matcher,
    buf: &mut Vec<char>,
) -> Option<u32> {
    let q = query.trim();
    if q.is_empty() {
        return Some(0);
    }
    let q_lower = q.to_ascii_lowercase();
    let name_lower = name.to_ascii_lowercase();
    let id_lower = id.to_ascii_lowercase();

    // Tier 4: exact match on name or id
    if name_lower == q_lower || id_lower == q_lower {
        return Some(100_000);
    }
    // Tier 3: prefix match on name or id
    if name_lower.starts_with(&q_lower) {
        return Some(85_000_u32.saturating_sub(name_lower.len().min(500) as u32));
    }
    if id_lower.starts_with(&q_lower) {
        return Some(80_000_u32.saturating_sub(id_lower.len().min(500) as u32));
    }
    // Tier 2: every query token is a substring of name or id
    let tokens: Vec<&str> = q_lower.split_whitespace().collect();
    if tokens
        .iter()
        .all(|t| name_lower.contains(t) || id_lower.contains(t))
    {
        let word_bonus = tokens
            .iter()
            .filter(|t| {
                name_lower
                    .split(|c: char| !c.is_alphanumeric())
                    .any(|w| w.starts_with(*t))
            })
            .count() as u32
            * 1000;
        return Some(60_000 + word_bonus - name_lower.len().min(500) as u32);
    }
    // Tier 1: every query token is a literal substring of full search metadata (brand, country, city, tags)
    let meta_lower = search_text.to_ascii_lowercase();
    if tokens.iter().all(|t| meta_lower.contains(t)) {
        return Some(40_000_u32.saturating_sub(name_lower.len().min(500) as u32));
    }
    // Tier 0: tight fuzzy match on NAME alone (never scattered across city/country/tags)
    let pat = Pattern::parse(q, CaseMatching::Ignore, Normalization::Smart);
    buf.clear();
    let score = pat.score(Utf32Str::new(name, buf), matcher)?;
    let min_score = (q.chars().count() as u32).saturating_mul(22).max(40);
    (score >= min_score).then_some(20_000 + score.min(19_999))
}

fn sort_tracks(scored: &mut [(usize, u32)], tracks: &[Track], sort: TrackSort) {
    match sort {
        TrackSort::Name => {}
        TrackSort::LengthDesc => scored.sort_unstable_by(|a, b| {
            cmp_opt_f32_desc(tracks[a.0].length_m, tracks[b.0].length_m).then_with(|| a.0.cmp(&b.0))
        }),
        TrackSort::PitboxesDesc => scored.sort_unstable_by(|a, b| {
            tracks[b.0]
                .pitboxes_num
                .cmp(&tracks[a.0].pitboxes_num)
                .then_with(|| a.0.cmp(&b.0))
        }),
        TrackSort::LayoutsDesc => scored.sort_unstable_by(|a, b| {
            tracks[b.0]
                .layouts
                .len()
                .cmp(&tracks[a.0].layouts.len())
                .then_with(|| a.0.cmp(&b.0))
        }),
    }
}

pub(crate) fn cmp_opt_f32_desc(a: Option<f32>, b: Option<f32>) -> std::cmp::Ordering {
    match (a, b) {
        (Some(x), Some(y)) => y.total_cmp(&x),
        (Some(_), None) => std::cmp::Ordering::Less,
        (None, Some(_)) => std::cmp::Ordering::Greater,
        (None, None) => std::cmp::Ordering::Equal,
    }
}

pub(crate) fn cmp_opt_f32_asc(a: Option<f32>, b: Option<f32>) -> std::cmp::Ordering {
    match (a, b) {
        (Some(x), Some(y)) => x.total_cmp(&y),
        (Some(_), None) => std::cmp::Ordering::Less,
        (None, Some(_)) => std::cmp::Ordering::Greater,
        (None, None) => std::cmp::Ordering::Equal,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;

    fn mock_track(id: &str, name: &str, country: &str, length_m: f32) -> Track {
        Track {
            id: id.into(),
            dir: PathBuf::new(),
            name: name.into(),
            country: country.into(),
            city: String::new(),
            length: String::new(),
            length_m: Some(length_m),
            pitboxes: String::new(),
            pitboxes_num: None,
            tags: Vec::new(),
            description: String::new(),
            layouts: Vec::new(),
            preview: None,
            outline: None,
            search_text: format!("{name} {country} {id}"),
        }
    }

    #[test]
    fn track_filter_facets_sort_and_rank() {
        let tracks = vec![
            mock_track("imola", "Imola", "Italy", 4909.0),
            mock_track("spa", "Spa-Francorchamps", "Belgium", 7004.0),
            mock_track("ks_monza", "Monza", "Italy", 5793.0),
        ];
        let mut engine = SearchEngine::new();

        let res = engine.filter_tracks(
            &tracks,
            &TrackFilter {
                sort: TrackSort::LengthDesc,
                ..Default::default()
            },
        );
        assert_eq!(res, vec![1, 2, 0]);

        let res = engine.filter_tracks(
            &tracks,
            &TrackFilter {
                country: Some("italy"),
                ..Default::default()
            },
        );
        assert_eq!(res, vec![0, 2]);

        let favs = HashSet::from(["spa".to_string()]);
        let res = engine.filter_tracks(
            &tracks,
            &TrackFilter {
                favorites: Some(&favs),
                ..Default::default()
            },
        );
        assert_eq!(res, vec![1]);

        let ranked = engine.rank("monza", tracks.iter().map(|t| t.search_text.as_str()));
        assert_eq!(ranked, vec![2]);
    }

    #[test]
    fn monza_search_does_not_match_fuji_city_subsequence() {
        let mk = |id: &str, name: &str, country: &str, city: &str| Track {
            id: id.into(),
            dir: std::path::PathBuf::new(),
            name: name.into(),
            country: country.into(),
            city: city.into(),
            length: "5000m".into(),
            length_m: Some(5000.0),
            pitboxes: "24".into(),
            pitboxes_num: Some(24),
            tags: vec![],
            description: String::new(),
            layouts: vec![],
            preview: None,
            outline: None,
            search_text: format!("{name} {country} {city} {id}"),
        };
        let tracks = vec![
            mk("monza", "Monza", "Italy", "Monza"),
            mk(
                "fuji_speedway",
                "Fuji Speedway GP",
                "Japan",
                "Oyama-Cho, Sunto District Shizuoka",
            ),
            mk("monza66", "Monza 1966", "Italy", "Monza"),
        ];
        let mut engine = SearchEngine::new();
        let hits = engine.filter_tracks(
            &tracks,
            &TrackFilter {
                query: "monza",
                ..Default::default()
            },
        );
        assert_eq!(hits, vec![0, 2], "Fuji Speedway GP must not match 'monza'");
    }
}

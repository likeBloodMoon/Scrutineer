use std::collections::HashSet;

use nucleo_matcher::pattern::{CaseMatching, Normalization, Pattern};
use nucleo_matcher::{Config, Matcher, Utf32Str};

use crate::model::{Car, Track};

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
pub struct CarFilter<'a> {
    pub query: &'a str,
    pub brand: Option<&'a str>,
    pub class: Option<&'a str>,
    pub favorites: Option<&'a HashSet<String>>,
    pub sort: CarSort,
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

    pub fn filter_cars(&mut self, cars: &[Car], filter: &CarFilter<'_>) -> Vec<usize> {
        let query = filter.query.trim();
        let pattern = (!query.is_empty())
            .then(|| Pattern::parse(query, CaseMatching::Ignore, Normalization::Smart));

        let mut scored: Vec<(usize, u32)> = Vec::with_capacity(cars.len());
        for (idx, car) in cars.iter().enumerate() {
            if let Some(favs) = filter.favorites
                && !favs.contains(&car.id)
            {
                continue;
            }
            if let Some(brand) = filter.brand
                && !car.brand.eq_ignore_ascii_case(brand)
            {
                continue;
            }
            if let Some(class) = filter.class
                && !car.class.eq_ignore_ascii_case(class)
            {
                continue;
            }

            match &pattern {
                Some(pat) => {
                    self.buf.clear();
                    let haystack = Utf32Str::new(&car.search_text, &mut self.buf);
                    if let Some(score) = pat.score(haystack, &mut self.matcher) {
                        scored.push((idx, score));
                    }
                }
                None => scored.push((idx, 0)),
            }
        }

        if pattern.is_some() {
            scored.sort_unstable_by(|a, b| b.1.cmp(&a.1).then_with(|| a.0.cmp(&b.0)));
        } else {
            sort_cars(&mut scored, cars, filter.sort);
        }

        scored.into_iter().map(|(idx, _)| idx).collect()
    }

    pub fn filter_tracks(&mut self, tracks: &[Track], filter: &TrackFilter<'_>) -> Vec<usize> {
        let query = filter.query.trim();
        let pattern = (!query.is_empty())
            .then(|| Pattern::parse(query, CaseMatching::Ignore, Normalization::Smart));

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
            match &pattern {
                Some(pat) => {
                    self.buf.clear();
                    let haystack = Utf32Str::new(&track.search_text, &mut self.buf);
                    if let Some(score) = pat.score(haystack, &mut self.matcher) {
                        scored.push((idx, score));
                    }
                }
                None => scored.push((idx, 0)),
            }
        }

        if pattern.is_some() {
            scored.sort_unstable_by(|a, b| b.1.cmp(&a.1).then_with(|| a.0.cmp(&b.0)));
        } else {
            sort_tracks(&mut scored, tracks, filter.sort);
        }

        scored.into_iter().map(|(idx, _)| idx).collect()
    }
}

fn sort_cars(scored: &mut [(usize, u32)], cars: &[Car], sort: CarSort) {
    match sort {
        CarSort::Name => {}
        CarSort::PowerDesc => scored.sort_unstable_by(|a, b| {
            cmp_opt_f32_desc(cars[a.0].specs.bhp_num, cars[b.0].specs.bhp_num)
                .then_with(|| a.0.cmp(&b.0))
        }),
        CarSort::WeightAsc => scored.sort_unstable_by(|a, b| {
            cmp_opt_f32_asc(cars[a.0].specs.weight_num, cars[b.0].specs.weight_num)
                .then_with(|| a.0.cmp(&b.0))
        }),
        CarSort::YearDesc => scored.sort_unstable_by(|a, b| {
            cars[b.0]
                .year_num
                .cmp(&cars[a.0].year_num)
                .then_with(|| a.0.cmp(&b.0))
        }),
        CarSort::SkinsDesc => scored.sort_unstable_by(|a, b| {
            cars[b.0]
                .skins
                .len()
                .cmp(&cars[a.0].skins.len())
                .then_with(|| a.0.cmp(&b.0))
        }),
    }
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

fn cmp_opt_f32_desc(a: Option<f32>, b: Option<f32>) -> std::cmp::Ordering {
    match (a, b) {
        (Some(x), Some(y)) => y.total_cmp(&x),
        (Some(_), None) => std::cmp::Ordering::Less,
        (None, Some(_)) => std::cmp::Ordering::Greater,
        (None, None) => std::cmp::Ordering::Equal,
    }
}

fn cmp_opt_f32_asc(a: Option<f32>, b: Option<f32>) -> std::cmp::Ordering {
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
    use crate::model::CarSpecs;
    use std::path::PathBuf;

    fn mock_car(id: &str, name: &str, brand: &str, class: &str, bhp: f32) -> Car {
        Car {
            id: id.into(),
            dir: PathBuf::new(),
            name: name.into(),
            brand: brand.into(),
            class: class.into(),
            country: String::new(),
            author: String::new(),
            year: None,
            year_num: None,
            tags: Vec::new(),
            description: String::new(),
            specs: CarSpecs {
                bhp_num: Some(bhp),
                ..Default::default()
            },
            power_curve: Vec::new(),
            torque_curve: Vec::new(),
            skins: Vec::new(),
            preview: None,
            badge: None,
            search_text: format!("{name} {brand} {class} {id}"),
        }
    }

    #[test]
    fn fuzzy_search_facets_and_sort_work() {
        let cars = vec![
            mock_car(
                "abarth500",
                "Abarth 500 EsseEsse",
                "Abarth",
                "street",
                160.0,
            ),
            mock_car(
                "ferrari_488_gt3",
                "Ferrari 488 GT3",
                "Ferrari",
                "race",
                550.0,
            ),
            mock_car(
                "porsche_911_gt3",
                "Porsche 911 GT3 R",
                "Porsche",
                "race",
                520.0,
            ),
        ];
        let mut engine = SearchEngine::new();

        let res = engine.filter_cars(
            &cars,
            &CarFilter {
                sort: CarSort::PowerDesc,
                ..Default::default()
            },
        );
        assert_eq!(res, vec![1, 2, 0]);

        let favs = HashSet::from(["abarth500".to_string()]);
        let res = engine.filter_cars(
            &cars,
            &CarFilter {
                favorites: Some(&favs),
                ..Default::default()
            },
        );
        assert_eq!(res, vec![0]);
    }
}

use nucleo_matcher::pattern::{CaseMatching, Normalization, Pattern};
use nucleo_matcher::{Config, Matcher, Utf32Str};

use crate::model::{Car, Track};

#[derive(Default)]
pub struct CarFilter<'a> {
    pub query: &'a str,
    pub brand: Option<&'a str>,
    pub class: Option<&'a str>,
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
        }

        scored.into_iter().map(|(idx, _)| idx).collect()
    }

    pub fn filter_tracks(
        &mut self,
        tracks: &[Track],
        query: &str,
        country: Option<&str>,
    ) -> Vec<usize> {
        let query = query.trim();
        let pattern = (!query.is_empty())
            .then(|| Pattern::parse(query, CaseMatching::Ignore, Normalization::Smart));

        let mut scored: Vec<(usize, u32)> = Vec::with_capacity(tracks.len());
        for (idx, track) in tracks.iter().enumerate() {
            if let Some(c) = country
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
        }

        scored.into_iter().map(|(idx, _)| idx).collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::CarSpecs;

    fn mock_car(id: &str, name: &str, brand: &str, class: &str) -> Car {
        Car {
            id: id.into(),
            name: name.into(),
            brand: brand.into(),
            class: class.into(),
            country: String::new(),
            year: None,
            tags: Vec::new(),
            description: String::new(),
            specs: CarSpecs::default(),
            skins: Vec::new(),
            preview: None,
            search_text: format!("{name} {brand} {class} {id}"),
        }
    }

    #[test]
    fn fuzzy_search_and_facets_work() {
        let cars = vec![
            mock_car("abarth500", "Abarth 500 EsseEsse", "Abarth", "street"),
            mock_car("ferrari_488_gt3", "Ferrari 488 GT3", "Ferrari", "race"),
            mock_car("porsche_911_gt3", "Porsche 911 GT3 R", "Porsche", "race"),
        ];
        let mut engine = SearchEngine::new();

        let res = engine.filter_cars(
            &cars,
            &CarFilter {
                query: "gt3",
                brand: None,
                class: Some("race"),
            },
        );
        assert_eq!(res.len(), 2);

        let res = engine.filter_cars(
            &cars,
            &CarFilter {
                query: "ab500",
                brand: Some("Abarth"),
                class: None,
            },
        );
        assert_eq!(res, vec![0]);
    }
}

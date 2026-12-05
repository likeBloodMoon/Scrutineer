use std::collections::{BTreeMap, HashMap, HashSet};
use std::path::PathBuf;

use nucleo_matcher::pattern::{CaseMatching, Normalization, Pattern};
use nucleo_matcher::{Config, Matcher, Utf32Str};

use crate::model::Car;
use crate::search::{CarSort, cmp_opt_f32_asc, cmp_opt_f32_desc};

/// Kunos base-game cars whose folder IDs predate the `ks_` prefix convention.
const OFFICIAL_CARS_WITHOUT_KS_PREFIX: &[&str] = &[
    "abarth500",
    "abarth500_s1",
    "alfa_romeo_giulietta_qv",
    "alfa_romeo_giulietta_qv_le",
    "bmw_1m",
    "bmw_1m_s3",
    "bmw_m3_e30",
    "bmw_m3_e30_drift",
    "bmw_m3_e30_dtm",
    "bmw_m3_e30_gra",
    "bmw_m3_e30_s1",
    "bmw_m3_e92",
    "bmw_m3_e92_drift",
    "bmw_m3_e92_s1",
    "bmw_m3_gt2",
    "bmw_z4",
    "bmw_z4_drift",
    "bmw_z4_gt3",
    "bmw_z4_s1",
    "ferrari_312t",
    "ferrari_458",
    "ferrari_458_gt2",
    "ferrari_458_s3",
    "ferrari_599xxevo",
    "ferrari_f40",
    "ferrari_f40_s3",
    "ferrari_laferrari",
    "ktm_xbow_r",
    "lotus_2_eleven",
    "lotus_2_eleven_gt4",
    "lotus_49",
    "lotus_98t",
    "lotus_elise_sc",
    "lotus_elise_sc_s1",
    "lotus_elise_sc_s2",
    "lotus_evora_gtc",
    "lotus_evora_gte",
    "lotus_evora_gte_carbon",
    "lotus_evora_gx",
    "lotus_evora_s",
    "lotus_evora_s_s2",
    "lotus_exige_240",
    "lotus_exige_240_s3",
    "lotus_exige_s",
    "lotus_exige_s_roadster",
    "lotus_exige_scura",
    "lotus_exige_v6_cup",
    "lotus_exos_125",
    "lotus_exos_125_s1",
    "mclaren_mp412c",
    "mclaren_mp412c_gt3",
    "mercedes_sls",
    "mercedes_sls_gt3",
    "p4-5_2011",
    "pagani_huayra",
    "pagani_zonda_r",
    "ruf_yellowbird",
    "shelby_cobra_427sc",
    "tatuusfa1",
];

/// Whether a car folder ID belongs to official Kunos content (base game or DLC).
pub fn is_official_car(id: &str) -> bool {
    id.starts_with("ks_") || OFFICIAL_CARS_WITHOUT_KS_PREFIX.contains(&id)
}

/// Official Kunos base-game tracks that do not use the `ks_` folder prefix.
const OFFICIAL_TRACKS_WITHOUT_KS_PREFIX: &[&str] = &[
    "drag",
    "drift",
    "imola",
    "magione",
    "monza",
    "monza66",
    "mugello",
    "nurburgring",
    "silverstone",
    "silverstone-international",
    "silverstone-national",
    "spa",
    "trento-bondone",
    "vallelunga",
];

/// Whether a track folder ID belongs to official Kunos content (base game or DLC).
pub fn is_official_track(id: &str) -> bool {
    id.starts_with("ks_") || OFFICIAL_TRACKS_WITHOUT_KS_PREFIX.contains(&id)
}

/// Normalize a brand string for variant merging: lowercase, ignore spaces/hyphens/underscores.
/// Example: `"Mercedes-Benz"`, `"Mercedes Benz"`, and `"mercedes_benz"` all map to `"mercedesbenz"`.
pub fn normalize_brand_key(raw: &str) -> String {
    raw.chars()
        .filter(|c| c.is_alphanumeric())
        .flat_map(char::to_lowercase)
        .collect()
}

/// Resolve a car's canonical brand display name using auto-normalization + user alias overrides.
pub fn resolve_brand_name(
    raw: &str,
    auto_canonical: &HashMap<String, String>,
    user_aliases: &HashMap<String, String>,
) -> String {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return String::new();
    }
    let key = normalize_brand_key(trimmed);
    if let Some(mapped) = user_aliases.get(&key) {
        return mapped.clone();
    }
    if let Some(canon) = auto_canonical.get(&key) {
        return canon.clone();
    }
    trimmed.to_string()
}

/// Resolve every car's `(display name, normalized key)` brand once, so query evaluation
/// does not re-normalize brand strings for every car on every keystroke.
pub fn build_car_brands(
    cars: &[Car],
    auto_canonical: &HashMap<String, String>,
    user_aliases: &HashMap<String, String>,
) -> Vec<(String, String)> {
    cars.iter()
        .map(|car| {
            let name = resolve_brand_name(&car.brand, auto_canonical, user_aliases);
            let key = normalize_brand_key(&name);
            (name, key)
        })
        .collect()
}

/// Build auto-canonical brand names across all cars (preferring the most frequent variant).
pub fn build_auto_brand_map(cars: &[Car]) -> HashMap<String, String> {
    let mut counts: HashMap<String, HashMap<String, usize>> = HashMap::new();
    for car in cars {
        let trimmed = car.brand.trim();
        if trimmed.is_empty() {
            continue;
        }
        let key = normalize_brand_key(trimmed);
        *counts
            .entry(key)
            .or_default()
            .entry(trimmed.to_string())
            .or_insert(0) += 1;
    }

    counts
        .into_iter()
        .map(|(key, variants)| {
            let best = variants
                .into_iter()
                .max_by(|a, b| a.1.cmp(&b.1).then_with(|| a.0.cmp(&b.0)))
                .map(|(name, _)| name)
                .unwrap_or_default();
            (key, best)
        })
        .collect()
}

/// Parsed unified query backing the search bar, pickers, chips, and range sliders.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct ParsedQuery {
    pub text_terms: Vec<String>,
    pub brands: Vec<String>,
    pub classes: Vec<String>,
    pub countries: Vec<String>,
    pub tags: Vec<String>,
    pub power_min: Option<f32>,
    pub power_max: Option<f32>,
    pub weight_min: Option<f32>,
    pub weight_max: Option<f32>,
    pub year_min: Option<u32>,
    pub year_max: Option<u32>,
}

impl ParsedQuery {
    pub fn parse(input: &str) -> Self {
        let mut q = Self::default();
        for tok in split_tokens(input) {
            if let Some(val) = strip_prefix_ci(&tok, "brand:") {
                push_unique_ci(&mut q.brands, unquote(val));
            } else if let Some(val) = strip_prefix_ci(&tok, "class:") {
                push_unique_ci(&mut q.classes, unquote(val));
            } else if let Some(val) = strip_prefix_ci(&tok, "country:") {
                push_unique_ci(&mut q.countries, unquote(val));
            } else if let Some(val) = strip_prefix_ci(&tok, "tag:") {
                push_unique_ci(&mut q.tags, unquote(val));
            } else if let Some((op, num)) = parse_range_token(&tok, "power") {
                match op {
                    '>' => q.power_min = Some(num),
                    '<' => q.power_max = Some(num),
                    _ => {}
                }
            } else if let Some((op, num)) = parse_range_token(&tok, "weight") {
                match op {
                    '>' => q.weight_min = Some(num),
                    '<' => q.weight_max = Some(num),
                    _ => {}
                }
            } else if let Some((op, num)) = parse_range_token(&tok, "year") {
                match op {
                    '>' => q.year_min = Some(num.round() as u32),
                    '<' => q.year_max = Some(num.round() as u32),
                    _ => {}
                }
            } else if !tok.is_empty() {
                q.text_terms.push(tok);
            }
        }
        q
    }

    pub fn to_query_string(&self) -> String {
        let mut parts = Vec::new();
        for b in &self.brands {
            parts.push(format!("brand:{}", quote_if_needed(b)));
        }
        for c in &self.classes {
            parts.push(format!("class:{}", quote_if_needed(c)));
        }
        for c in &self.countries {
            parts.push(format!("country:{}", quote_if_needed(c)));
        }
        for t in &self.tags {
            parts.push(format!("tag:{}", quote_if_needed(t)));
        }
        if let Some(v) = self.power_min {
            parts.push(format!("power>{}", v.round() as i32));
        }
        if let Some(v) = self.power_max {
            parts.push(format!("power<{}", v.round() as i32));
        }
        if let Some(v) = self.weight_min {
            parts.push(format!("weight>{}", v.round() as i32));
        }
        if let Some(v) = self.weight_max {
            parts.push(format!("weight<{}", v.round() as i32));
        }
        if let Some(v) = self.year_min {
            parts.push(format!("year>{v}"));
        }
        if let Some(v) = self.year_max {
            parts.push(format!("year<{v}"));
        }
        parts.extend(self.text_terms.iter().cloned());
        parts.join(" ")
    }

    pub fn has_structured_filters(&self) -> bool {
        !self.brands.is_empty()
            || !self.classes.is_empty()
            || !self.countries.is_empty()
            || !self.tags.is_empty()
            || self.power_min.is_some()
            || self.power_max.is_some()
            || self.weight_min.is_some()
            || self.weight_max.is_some()
            || self.year_min.is_some()
            || self.year_max.is_some()
    }

    pub fn has_any_filter(&self) -> bool {
        self.has_structured_filters() || !self.text_terms.is_empty()
    }

    pub fn toggle_brand(&mut self, brand: &str) {
        let key = normalize_brand_key(brand);
        if let Some(pos) = self
            .brands
            .iter()
            .position(|b| normalize_brand_key(b) == key)
        {
            self.brands.remove(pos);
        } else {
            self.brands.push(brand.to_string());
        }
    }

    pub fn toggle_class(&mut self, class: &str) {
        toggle_ci(&mut self.classes, class);
    }

    pub fn toggle_country(&mut self, country: &str) {
        toggle_ci(&mut self.countries, country);
    }

    pub fn toggle_tag(&mut self, tag: &str) {
        toggle_ci(&mut self.tags, tag);
    }

    pub fn free_text(&self) -> String {
        self.text_terms.join(" ")
    }
}

#[derive(Debug, Clone)]
pub struct BrandFacet {
    pub name: String,
    pub key: String,
    pub count: usize,
    pub badge: Option<PathBuf>,
}

#[derive(Debug, Clone)]
pub struct FacetOption {
    pub name: String,
    pub count: usize,
}

#[derive(Debug, Clone, Default)]
pub struct FacetCounts {
    pub brands: Vec<BrandFacet>,
    pub classes: Vec<FacetOption>,
    pub countries: Vec<FacetOption>,
    pub tags: Vec<FacetOption>,
    pub power_bounds: (f32, f32),
    pub weight_bounds: (f32, f32),
    pub year_bounds: (u32, u32),
}

#[derive(Copy, Clone, Debug, Default, PartialEq, Eq)]
pub enum SourceKind {
    #[default]
    All,
    Official,
    Mod,
}

/// Evaluate unified query + extra flags (source, favourites) and return filtered indices
/// AND cross-faceted live counts (each facet's counts respect all OTHER active filters).
///
/// `car_brands` must come from [`build_car_brands`] for the same `cars` slice.
/// Class, country and tag facets are merged case-insensitively (first-seen spelling wins).
pub fn evaluate_car_query(
    cars: &[Car],
    car_brands: &[(String, String)],
    query: &ParsedQuery,
    source: SourceKind,
    favorites: Option<&HashSet<String>>,
    sort: CarSort,
) -> (Vec<usize>, FacetCounts) {
    debug_assert_eq!(cars.len(), car_brands.len());
    let free = query.free_text();
    let pattern = (!free.is_empty())
        .then(|| Pattern::parse(&free, CaseMatching::Ignore, Normalization::Smart));
    let mut matcher = Matcher::new(Config::DEFAULT);
    let mut buf = Vec::with_capacity(256);

    // Pre-collect all distinct facet values & global numeric bounds.
    let mut all_brands: BTreeMap<String, (String, Option<PathBuf>, usize)> = BTreeMap::new();
    // Keyed by lowercase value -> (display spelling, count).
    let mut all_classes: BTreeMap<String, (String, usize)> = BTreeMap::new();
    let mut all_countries: BTreeMap<String, (String, usize)> = BTreeMap::new();
    let mut all_tags: BTreeMap<String, (String, usize)> = BTreeMap::new();

    let mut min_bhp = f32::MAX;
    let mut max_bhp = 0.0_f32;
    let mut min_wt = f32::MAX;
    let mut max_wt = 0.0_f32;
    let mut min_yr = u32::MAX;
    let mut max_yr = 0_u32;

    let mut scored: Vec<(usize, u32)> = Vec::with_capacity(cars.len());

    let brand_keys: Vec<String> = query
        .brands
        .iter()
        .map(|b| normalize_brand_key(b))
        .collect();

    for (idx, car) in cars.iter().enumerate() {
        let (brand_name, brand_key) = &car_brands[idx];
        let class_key = car.class.to_lowercase();
        let country_key = car.country.to_lowercase();
        let tag_keys: Vec<String> = car.tags.iter().map(|t| t.to_lowercase()).collect();

        if !brand_name.is_empty() {
            let entry = all_brands
                .entry(brand_key.clone())
                .or_insert_with(|| (brand_name.clone(), car.badge.clone(), 0));
            if entry.1.is_none() && car.badge.is_some() {
                entry.1 = car.badge.clone();
            }
        }
        if !car.class.is_empty() {
            all_classes
                .entry(class_key.clone())
                .or_insert_with(|| (car.class.clone(), 0));
        }
        if !car.country.is_empty() {
            all_countries
                .entry(country_key.clone())
                .or_insert_with(|| (car.country.clone(), 0));
        }
        for (t, key) in car.tags.iter().zip(&tag_keys) {
            all_tags
                .entry(key.clone())
                .or_insert_with(|| (t.clone(), 0));
        }
        if let Some(bhp) = car.specs.bhp_num {
            min_bhp = min_bhp.min(bhp);
            max_bhp = max_bhp.max(bhp);
        }
        if let Some(wt) = car.specs.weight_num {
            min_wt = min_wt.min(wt);
            max_wt = max_wt.max(wt);
        }
        if let Some(yr) = car.year_num {
            min_yr = min_yr.min(yr);
            max_yr = max_yr.max(yr);
        }

        // Base filters (source, favorites, ranges, free text)
        let match_source = match source {
            SourceKind::All => true,
            SourceKind::Official => is_official_car(&car.id),
            SourceKind::Mod => !is_official_car(&car.id),
        };
        if !match_source {
            continue;
        }
        if let Some(favs) = favorites
            && !favs.contains(&car.id)
        {
            continue;
        }
        if !matches_ranges(car, query) {
            continue;
        }
        let text_score = match &pattern {
            Some(pat) => {
                buf.clear();
                let hay = Utf32Str::new(&car.search_text, &mut buf);
                let Some(s) = pat.score(hay, &mut matcher) else {
                    continue;
                };
                s
            }
            None => 0,
        };

        let match_brand = brand_keys.is_empty() || brand_keys.iter().any(|k| k == brand_key);
        let match_class = query.classes.is_empty()
            || query
                .classes
                .iter()
                .any(|c| car.class.eq_ignore_ascii_case(c));
        let match_country = query.countries.is_empty()
            || query
                .countries
                .iter()
                .any(|c| car.country.eq_ignore_ascii_case(c));
        let match_tags = query.tags.is_empty()
            || query
                .tags
                .iter()
                .all(|qt| car.tags.iter().any(|ct| ct.eq_ignore_ascii_case(qt)));

        // Cross-faceted live counts (each facet ignores its own filter)
        if match_class
            && match_country
            && match_tags
            && !brand_key.is_empty()
            && let Some(entry) = all_brands.get_mut(brand_key)
        {
            entry.2 += 1;
        }
        if match_brand
            && match_country
            && match_tags
            && !car.class.is_empty()
            && let Some(c) = all_classes.get_mut(&class_key)
        {
            c.1 += 1;
        }
        if match_brand
            && match_class
            && match_tags
            && !car.country.is_empty()
            && let Some(c) = all_countries.get_mut(&country_key)
        {
            c.1 += 1;
        }
        if match_brand && match_class && match_country {
            let mut counted: Vec<&String> = Vec::with_capacity(tag_keys.len());
            for key in &tag_keys {
                if counted.contains(&key) {
                    continue;
                }
                counted.push(key);
                if let Some(c) = all_tags.get_mut(key) {
                    c.1 += 1;
                }
            }
        }

        if match_brand && match_class && match_country && match_tags {
            scored.push((idx, text_score));
        }
    }

    if pattern.is_some() {
        scored.sort_unstable_by(|a, b| b.1.cmp(&a.1).then_with(|| a.0.cmp(&b.0)));
    } else {
        sort_car_indices(&mut scored, cars, sort);
    }

    let mut brands: Vec<BrandFacet> = all_brands
        .into_iter()
        .map(|(key, (name, badge, count))| BrandFacet {
            name,
            key,
            count,
            badge,
        })
        .collect();
    brands.sort_unstable_by(|a, b| {
        a.name
            .to_ascii_lowercase()
            .cmp(&b.name.to_ascii_lowercase())
    });

    let classes: Vec<FacetOption> = all_classes
        .into_values()
        .map(|(name, count)| FacetOption { name, count })
        .collect();
    let countries: Vec<FacetOption> = all_countries
        .into_values()
        .map(|(name, count)| FacetOption { name, count })
        .collect();
    let mut tags: Vec<FacetOption> = all_tags
        .into_values()
        .map(|(name, count)| FacetOption { name, count })
        .collect();
    tags.sort_unstable_by(|a, b| b.count.cmp(&a.count).then_with(|| a.name.cmp(&b.name)));

    let facets = FacetCounts {
        brands,
        classes,
        countries,
        tags,
        power_bounds: if min_bhp <= max_bhp {
            (min_bhp, max_bhp)
        } else {
            (0.0, 1200.0)
        },
        weight_bounds: if min_wt <= max_wt {
            (min_wt, max_wt)
        } else {
            (500.0, 2500.0)
        },
        year_bounds: if min_yr <= max_yr {
            (min_yr, max_yr)
        } else {
            (1960, 2026)
        },
    };

    (scored.into_iter().map(|(i, _)| i).collect(), facets)
}

/// Generate autocomplete token suggestions for the current trailing search token.
pub fn autocomplete_query(raw_query: &str, facets: &FacetCounts) -> Vec<String> {
    let trailing = raw_query.split_whitespace().last().unwrap_or("");
    if trailing.is_empty() {
        return Vec::new();
    }
    let lower = trailing.to_ascii_lowercase();
    let mut out = Vec::new();

    if let Some(val) = lower.strip_prefix("brand:") {
        for b in &facets.brands {
            if b.name.to_ascii_lowercase().contains(val) {
                out.push(format!("brand:{}", quote_if_needed(&b.name)));
            }
        }
    } else if let Some(val) = lower.strip_prefix("class:") {
        for c in &facets.classes {
            if c.name.to_ascii_lowercase().contains(val) {
                out.push(format!("class:{}", quote_if_needed(&c.name)));
            }
        }
    } else if let Some(val) = lower.strip_prefix("country:") {
        for c in &facets.countries {
            if c.name.to_ascii_lowercase().contains(val) {
                out.push(format!("country:{}", quote_if_needed(&c.name)));
            }
        }
    } else if let Some(val) = lower.strip_prefix("tag:") {
        for t in &facets.tags {
            if t.name.to_ascii_lowercase().contains(val) {
                out.push(format!("tag:{}", quote_if_needed(&t.name)));
            }
        }
    } else {
        for kw in [
            "brand:", "class:", "country:", "tag:", "power>", "weight<", "year>",
        ] {
            if kw.starts_with(&lower) && kw != lower {
                out.push(kw.to_string());
            }
        }
    }

    out.truncate(8);
    out
}

fn matches_ranges(car: &Car, q: &ParsedQuery) -> bool {
    if let Some(min) = q.power_min
        && !car.specs.bhp_num.is_some_and(|v| v >= min)
    {
        return false;
    }
    if let Some(max) = q.power_max
        && !car.specs.bhp_num.is_some_and(|v| v <= max)
    {
        return false;
    }
    if let Some(min) = q.weight_min
        && !car.specs.weight_num.is_some_and(|v| v >= min)
    {
        return false;
    }
    if let Some(max) = q.weight_max
        && !car.specs.weight_num.is_some_and(|v| v <= max)
    {
        return false;
    }
    if let Some(min) = q.year_min
        && car.year_num.is_none_or(|v| v < min)
    {
        return false;
    }
    if let Some(max) = q.year_max
        && car.year_num.is_none_or(|v| v > max)
    {
        return false;
    }
    true
}

fn sort_car_indices(scored: &mut [(usize, u32)], cars: &[Car], sort: CarSort) {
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

fn split_tokens(input: &str) -> Vec<String> {
    let mut tokens = Vec::new();
    let mut cur = String::new();
    let mut in_quotes = false;
    for ch in input.chars() {
        match ch {
            '"' => {
                in_quotes = !in_quotes;
                cur.push(ch);
            }
            c if c.is_whitespace() && !in_quotes => {
                if !cur.is_empty() {
                    tokens.push(std::mem::take(&mut cur));
                }
            }
            other => cur.push(other),
        }
    }
    if !cur.is_empty() {
        tokens.push(cur);
    }
    tokens
}

fn strip_prefix_ci<'a>(s: &'a str, prefix: &str) -> Option<&'a str> {
    let n = prefix.len();
    if s.len() >= n && s.is_char_boundary(n) && s[..n].eq_ignore_ascii_case(prefix) {
        Some(&s[n..])
    } else {
        None
    }
}

fn parse_range_token(tok: &str, field: &str) -> Option<(char, f32)> {
    let rest = strip_prefix_ci(tok, field)?;
    let (op, num_str) = if let Some(s) = rest.strip_prefix(">=") {
        ('>', s)
    } else if let Some(s) = rest.strip_prefix("<=") {
        ('<', s)
    } else if let Some(s) = rest.strip_prefix('>') {
        ('>', s)
    } else {
        ('<', rest.strip_prefix('<')?)
    };
    let num = num_str.trim().parse::<f32>().ok()?;
    Some((op, num))
}

fn unquote(s: &str) -> String {
    s.trim().trim_matches('"').to_string()
}

fn quote_if_needed(s: &str) -> String {
    if s.contains(' ') {
        format!("\"{s}\"")
    } else {
        s.to_string()
    }
}

fn push_unique_ci(vec: &mut Vec<String>, val: String) {
    if !val.is_empty() && !vec.iter().any(|v| v.eq_ignore_ascii_case(&val)) {
        vec.push(val);
    }
}

fn toggle_ci(vec: &mut Vec<String>, val: &str) {
    if let Some(pos) = vec.iter().position(|v| v.eq_ignore_ascii_case(val)) {
        vec.remove(pos);
    } else {
        vec.push(val.to_string());
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::CarSpecs;

    fn sample_car(
        id: &str,
        brand: &str,
        class: &str,
        country: &str,
        bhp: f32,
        wt: f32,
        yr: u32,
    ) -> Car {
        Car {
            id: id.into(),
            dir: PathBuf::new(),
            name: format!("{brand} {class}"),
            brand: brand.into(),
            class: class.into(),
            country: country.into(),
            author: String::new(),
            year: Some(yr.to_string()),
            year_num: Some(yr),
            tags: vec!["gt3".into(), "rwd".into()],
            description: String::new(),
            specs: CarSpecs {
                bhp_num: Some(bhp),
                weight_num: Some(wt),
                ..Default::default()
            },
            power_curve: Vec::new(),
            torque_curve: Vec::new(),
            skins: Vec::new(),
            preview: None,
            badge: None,
            search_text: format!("{brand} {class} {country} {id}"),
        }
    }

    #[test]
    fn parses_and_roundtrips_unified_query() {
        let q = ParsedQuery::parse(
            r#"brand:"Mercedes-Benz" class:race power>500 weight<1300 year>2020 gt3"#,
        );
        assert_eq!(q.brands, vec!["Mercedes-Benz"]);
        assert_eq!(q.classes, vec!["race"]);
        assert_eq!(q.power_min, Some(500.0));
        assert_eq!(q.weight_max, Some(1300.0));
        assert_eq!(q.year_min, Some(2020));
        assert_eq!(q.text_terms, vec!["gt3"]);

        let roundtrip = ParsedQuery::parse(&q.to_query_string());
        assert_eq!(roundtrip, q);
    }

    #[test]
    fn merges_brand_variants_and_computes_cross_faceted_counts() {
        let cars = vec![
            sample_car(
                "c1",
                "Mercedes-Benz",
                "race",
                "Germany",
                570.0,
                1250.0,
                2024,
            ),
            sample_car(
                "c2",
                "Mercedes Benz",
                "street",
                "Germany",
                510.0,
                1500.0,
                2022,
            ),
            sample_car("c3", "Dodge", "race", "USA", 640.0, 1320.0, 2023),
        ];
        let auto = build_auto_brand_map(&cars);
        let brands = build_car_brands(&cars, &auto, &HashMap::new());
        let q = ParsedQuery::parse("class:race");

        let (matched, facets) =
            evaluate_car_query(&cars, &brands, &q, SourceKind::All, None, CarSort::Name);
        assert_eq!(matched, vec![0, 2]);
        // Mercedes-Benz and Mercedes Benz merged into 1 brand with 1 race car!
        assert_eq!(facets.brands.len(), 2);
        let mb = facets
            .brands
            .iter()
            .find(|b| b.key == "mercedesbenz")
            .unwrap();
        assert_eq!(mb.count, 1);
        // Class counts ignore class:race, so street still shows count 1!
        let street = facets.classes.iter().find(|c| c.name == "street").unwrap();
        assert_eq!(street.count, 1);
    }

    #[test]
    fn facets_merge_case_variants() {
        let cars = vec![
            sample_car("c1", "BMW", "race", "Germany", 500.0, 1200.0, 2020),
            sample_car("c2", "BMW", "Race", "germany", 500.0, 1200.0, 2020),
        ];
        let brands = build_car_brands(&cars, &build_auto_brand_map(&cars), &HashMap::new());
        let (matched, facets) = evaluate_car_query(
            &cars,
            &brands,
            &ParsedQuery::parse("class:RACE"),
            SourceKind::All,
            None,
            CarSort::Name,
        );
        assert_eq!(matched, vec![0, 1]);
        assert_eq!(facets.classes.len(), 1);
        assert_eq!(facets.classes[0].count, 2);
        assert_eq!(facets.countries.len(), 1);
        assert_eq!(
            facets.tags.iter().find(|t| t.name == "gt3").unwrap().count,
            2
        );
    }

    #[test]
    fn official_source_includes_legacy_kunos_ids() {
        assert!(is_official_car("ks_porsche_911_gt3_r_2016"));
        assert!(is_official_car("abarth500"));
        assert!(is_official_car("p4-5_2011"));
        assert!(!is_official_car("rss_formula_hybrid_2023"));
    }
}

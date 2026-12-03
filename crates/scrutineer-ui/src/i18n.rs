#[derive(Copy, Clone, Debug, Default, PartialEq, Eq)]
pub enum Locale {
    #[default]
    En,
    De,
    Hu,
    SrLatn,
}

impl Locale {
    pub const ALL: [Self; 4] = [Self::En, Self::De, Self::Hu, Self::SrLatn];

    pub fn label(self) -> &'static str {
        match self {
            Self::En => "English",
            Self::De => "Deutsch",
            Self::Hu => "Magyar",
            Self::SrLatn => "Srpski (latinica)",
        }
    }
}

/// Centralized message lookup using Fluent-style IDs (zero hardcoded UI copy in screens).
/// shortcut: static match table until `.ftl` files are loaded via `fluent` crate in Phase 1.
pub fn tr(locale: Locale, id: &'static str) -> &'static str {
    match (locale, id) {
        // Sidebar
        (Locale::De, "nav-drive") => "Fahren",
        (Locale::Hu, "nav-drive") => "Vezetés",
        (Locale::SrLatn, "nav-drive") => "Vožnja",
        (_, "nav-drive") => "Drive",

        (Locale::De, "nav-library") => "Bibliothek",
        (Locale::Hu, "nav-library") => "Könyvtár",
        (Locale::SrLatn, "nav-library") => "Biblioteka",
        (_, "nav-library") => "Library",

        (Locale::De, "nav-online") => "Online",
        (Locale::Hu, "nav-online") => "Online",
        (Locale::SrLatn, "nav-online") => "Onlajn",
        (_, "nav-online") => "Online",

        (Locale::De, "nav-mods") => "Modifikationen",
        (Locale::Hu, "nav-mods") => "Modok",
        (Locale::SrLatn, "nav-mods") => "Modovi",
        (_, "nav-mods") => "Mods",

        (_, "nav-evo") => "EVO",

        (Locale::De, "nav-settings") => "Einstellungen",
        (Locale::Hu, "nav-settings") => "Beállítások",
        (Locale::SrLatn, "nav-settings") => "Podešavanja",
        (_, "nav-settings") => "Settings",

        // First Run
        (Locale::De, "first-run-title") => "Willkommen bei Scrutineer",
        (Locale::Hu, "first-run-title") => "Üdvözöl a Scrutineer",
        (Locale::SrLatn, "first-run-title") => "Dobrodošli u Scrutineer",
        (_, "first-run-title") => "Welcome to Scrutineer",

        (Locale::De, "first-run-confirm") => "Sieht gut aus",
        (Locale::Hu, "first-run-confirm") => "Rendben van",
        (Locale::SrLatn, "first-run-confirm") => "Izgleda dobro",
        (_, "first-run-confirm") => "Looks right",

        (Locale::De, "first-run-pick-folder") => "Ordner auswählen…",
        (Locale::Hu, "first-run-pick-folder") => "Mappa kiválasztása…",
        (Locale::SrLatn, "first-run-pick-folder") => "Izaberi fasciklu…",
        (_, "first-run-pick-folder") => "Choose folder…",

        // Library
        (Locale::De, "lib-cars") => "Fahrzeuge",
        (Locale::Hu, "lib-cars") => "Autók",
        (Locale::SrLatn, "lib-cars") => "Automobili",
        (_, "lib-cars") => "Cars",

        (Locale::De, "lib-tracks") => "Strecken",
        (Locale::Hu, "lib-tracks") => "Pályák",
        (Locale::SrLatn, "lib-tracks") => "Staze",
        (_, "lib-tracks") => "Tracks",

        (Locale::De, "lib-skins") => "Lackierungen",
        (Locale::Hu, "lib-skins") => "Festések",
        (Locale::SrLatn, "lib-skins") => "Boje",
        (_, "lib-skins") => "Skins",

        (Locale::De, "search-placeholder") => "Fahrzeuge, Strecken, Tags durchsuchen… (/)",
        (Locale::Hu, "search-placeholder") => "Autók, pályák, címkék keresése… (/)",
        (Locale::SrLatn, "search-placeholder") => "Pretraži automobile, staze, oznake… (/)",
        (_, "search-placeholder") => "Search cars, tracks, tags… (/)",

        (Locale::De, "cmd-palette-placeholder") => "Fahrzeuge, Strecken, Aktionen durchsuchen…",
        (Locale::Hu, "cmd-palette-placeholder") => "Autók, pályák, műveletek keresése…",
        (Locale::SrLatn, "cmd-palette-placeholder") => "Pretraži automobile, staze, akcije…",
        (_, "cmd-palette-placeholder") => "Search cars, tracks, or actions…",

        (Locale::De, "btn-open-folder") => "Ordner öffnen",
        (Locale::Hu, "btn-open-folder") => "Mappa megnyitása",
        (Locale::SrLatn, "btn-open-folder") => "Otvori fasciklu",
        (_, "btn-open-folder") => "Open folder",

        (Locale::De, "btn-rescan") => "Neu einlesen",
        (Locale::Hu, "btn-rescan") => "Újraolvasás",
        (Locale::SrLatn, "btn-rescan") => "Ponovo skeniraj",
        (_, "btn-rescan") => "Rescan",

        (Locale::De, "btn-clear-filters") => "Filter zurücksetzen",
        (Locale::Hu, "btn-clear-filters") => "Szűrők törlése",
        (Locale::SrLatn, "btn-clear-filters") => "Očisti filtere",
        (_, "btn-clear-filters") => "Clear filters",

        (_, "evo-track-scope-notice") => {
            "Scrutineer manages EVO .kspkg car mods only. EVO track mods require patching content.kspkg and are not supported to keep your game files safe."
        }

        _ => id,
    }
}

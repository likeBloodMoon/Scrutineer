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

        (Locale::De, "status-scanning") => "Bibliothek wird eingelesen…",
        (Locale::Hu, "status-scanning") => "Könyvtár beolvasása…",
        (Locale::SrLatn, "status-scanning") => "Skeniranje biblioteke…",
        (_, "status-scanning") => "Scanning library…",

        (Locale::De, "status-ready") => "Bereit · {cars} Autos, {tracks} Strecken ({ms} ms)",
        (Locale::Hu, "status-ready") => "Kész · {cars} autó, {tracks} pálya ({ms} ms)",
        (Locale::SrLatn, "status-ready") => "Spremno · {cars} automobila, {tracks} staza ({ms} ms)",
        (_, "status-ready") => "Ready · {cars} cars, {tracks} tracks ({ms} ms)",

        (Locale::De, "status-idle") => "Leerlauf",
        (Locale::Hu, "status-idle") => "Tétlen",
        (Locale::SrLatn, "status-idle") => "Neaktivno",
        (_, "status-idle") => "Idle",

        (Locale::De, "warn-broken-metadata") => "{n} Einträge mit fehlerhaften Metadaten",
        (Locale::Hu, "warn-broken-metadata") => "{n} elem metaadatai hibásak",
        (Locale::SrLatn, "warn-broken-metadata") => "{n} stavki ima neispravne metapodatke",
        (_, "warn-broken-metadata") => "{n} items have broken metadata",

        (Locale::De, "warn-broken-metadata-one") => "1 Eintrag mit fehlerhaften Metadaten",
        (Locale::Hu, "warn-broken-metadata-one") => "1 elem metaadatai hibásak",
        (Locale::SrLatn, "warn-broken-metadata-one") => "1 stavka ima neispravne metapodatke",
        (_, "warn-broken-metadata-one") => "1 item has broken metadata",

        (Locale::De, "btn-view") => "Anzeigen",
        (Locale::Hu, "btn-view") => "Megtekintés",
        (Locale::SrLatn, "btn-view") => "Prikaži",
        (_, "btn-view") => "View",

        (Locale::De, "empty-cars-title") => "Keine Autos entsprechen dem Filter",
        (Locale::Hu, "empty-cars-title") => "Nincs a szűrőnek megfelelő autó",
        (Locale::SrLatn, "empty-cars-title") => "Nijedan automobil ne odgovara filteru",
        (_, "empty-cars-title") => "No cars match your filter",

        (Locale::De, "empty-cars-body") => "Suche leeren oder wieder alle Quellen anzeigen.",
        (Locale::Hu, "empty-cars-body") => {
            "Töröld a keresést, vagy válts vissza az összes forrásra."
        }
        (Locale::SrLatn, "empty-cars-body") => "Obrišite pretragu ili se vratite na sve izvore.",
        (_, "empty-cars-body") => "Try clearing your search or switching back to All sources.",

        (Locale::De, "empty-tracks-title") => "Keine Strecken entsprechen dem Filter",
        (Locale::Hu, "empty-tracks-title") => "Nincs a szűrőnek megfelelő pálya",
        (Locale::SrLatn, "empty-tracks-title") => "Nijedna staza ne odgovara filteru",
        (_, "empty-tracks-title") => "No tracks match your filter",

        (Locale::De, "empty-tracks-body") => "Suche oder Länderfilter leeren.",
        (Locale::Hu, "empty-tracks-body") => "Töröld a keresést vagy az országszűrőt.",
        (Locale::SrLatn, "empty-tracks-body") => "Obrišite pretragu ili filter zemlje.",
        (_, "empty-tracks-body") => "Try clearing your search or country filter.",

        (Locale::De, "err-ac-not-set-title") => "Assetto-Corsa-Ordner nicht festgelegt",
        (Locale::Hu, "err-ac-not-set-title") => "Az Assetto Corsa mappa nincs beállítva",
        (Locale::SrLatn, "err-ac-not-set-title") => "Assetto Corsa fascikla nije podešena",
        (_, "err-ac-not-set-title") => "Assetto Corsa folder not set",

        (Locale::De, "err-ac-not-set-body") => {
            "Wähle in den Einstellungen deinen Assetto-Corsa-Installationsordner, um die Bibliothek einzulesen."
        }
        (Locale::Hu, "err-ac-not-set-body") => {
            "Válaszd ki az Assetto Corsa telepítési mappáját a Beállításokban a könyvtár beolvasásához."
        }
        (Locale::SrLatn, "err-ac-not-set-body") => {
            "Izaberite instalacionu fasciklu Assetto Corsa u Podešavanjima da biste skenirali biblioteku."
        }
        (_, "err-ac-not-set-body") => {
            "Select your Assetto Corsa install directory in Settings to scan your library."
        }

        (Locale::De, "btn-open-settings") => "Einstellungen öffnen",
        (Locale::Hu, "btn-open-settings") => "Beállítások megnyitása",
        (Locale::SrLatn, "btn-open-settings") => "Otvori podešavanja",
        (_, "btn-open-settings") => "Open Settings",

        (Locale::De, "err-invalid-folder-title") => "Ungültiger Ordner",
        (Locale::Hu, "err-invalid-folder-title") => "Érvénytelen mappa",
        (Locale::SrLatn, "err-invalid-folder-title") => "Neispravna fascikla",
        (_, "err-invalid-folder-title") => "Invalid folder",

        (Locale::De, "err-no-content-dir") => "Dieser Ordner enthält kein content/-Verzeichnis.",
        (Locale::Hu, "err-no-content-dir") => "Ez a mappa nem tartalmaz content/ könyvtárat.",
        (Locale::SrLatn, "err-no-content-dir") => "Ova fascikla ne sadrži content/ direktorijum.",
        (_, "err-no-content-dir") => "This folder doesn't contain a content/ directory.",

        _ => id,
    }
}

/// [`tr`] with `{name}` placeholders substituted, e.g. `trf(l, "status-idle", &[])`.
pub fn trf(locale: Locale, id: &'static str, args: &[(&str, &str)]) -> String {
    let mut out = tr(locale, id).to_string();
    for (name, value) in args {
        out = out.replace(&format!("{{{name}}}"), value);
    }
    out
}

impl Locale {
    /// Stable code used when persisting the chosen language.
    pub fn code(self) -> &'static str {
        match self {
            Self::En => "en",
            Self::De => "de",
            Self::Hu => "hu",
            Self::SrLatn => "sr-Latn",
        }
    }

    pub fn from_code(code: &str) -> Option<Self> {
        Self::ALL
            .into_iter()
            .find(|l| l.code().eq_ignore_ascii_case(code))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const KEYS: &[&str] = &[
        "btn-clear-filters",
        "btn-open-folder",
        "btn-rescan",
        "cmd-palette-placeholder",
        "evo-track-scope-notice",
        "first-run-confirm",
        "first-run-pick-folder",
        "first-run-title",
        "lib-cars",
        "lib-skins",
        "lib-tracks",
        "nav-drive",
        "nav-evo",
        "nav-library",
        "nav-mods",
        "nav-online",
        "nav-settings",
        "search-placeholder",
        "status-scanning",
        "status-ready",
        "status-idle",
        "warn-broken-metadata",
        "warn-broken-metadata-one",
        "btn-view",
        "empty-cars-title",
        "empty-cars-body",
        "empty-tracks-title",
        "empty-tracks-body",
        "err-ac-not-set-title",
        "err-ac-not-set-body",
        "btn-open-settings",
        "err-invalid-folder-title",
        "err-no-content-dir",
    ];

    #[test]
    fn every_key_resolves_in_every_locale() {
        for &key in KEYS {
            for locale in Locale::ALL {
                assert_ne!(tr(locale, key), key, "{key} missing for {locale:?}");
            }
        }
    }

    #[test]
    fn substitutes_placeholders_and_roundtrips_codes() {
        assert_eq!(
            trf(Locale::En, "warn-broken-metadata", &[("n", "3")]),
            "3 items have broken metadata"
        );
        for locale in Locale::ALL {
            assert_eq!(Locale::from_code(locale.code()), Some(locale));
        }
    }
}

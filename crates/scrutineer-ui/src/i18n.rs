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

        (Locale::De, "drive-title") => "Schnelles Fahren",
        (Locale::Hu, "drive-title") => "Gyors vezetés",
        (Locale::SrLatn, "drive-title") => "Brza vožnja",
        (_, "drive-title") => "Quick Drive",

        (Locale::De, "drive-car") => "Auto",
        (Locale::Hu, "drive-car") => "Autó",
        (Locale::SrLatn, "drive-car") => "Automobil",
        (_, "drive-car") => "Car",

        (Locale::De, "drive-track") => "Strecke",
        (Locale::Hu, "drive-track") => "Pálya",
        (Locale::SrLatn, "drive-track") => "Staza",
        (_, "drive-track") => "Track",

        (Locale::De, "drive-change") => "Ändern",
        (Locale::Hu, "drive-change") => "Módosítás",
        (Locale::SrLatn, "drive-change") => "Promeni",
        (_, "drive-change") => "Change",

        (Locale::De, "drive-pick-car") => "Wähle ein Auto in der Bibliothek",
        (Locale::Hu, "drive-pick-car") => "Válassz autót a Könyvtárban",
        (Locale::SrLatn, "drive-pick-car") => "Izaberite automobil u Biblioteci",
        (_, "drive-pick-car") => "Pick a car in the Library",

        (Locale::De, "drive-pick-track") => "Wähle eine Strecke in der Bibliothek",
        (Locale::Hu, "drive-pick-track") => "Válassz pályát a Könyvtárban",
        (Locale::SrLatn, "drive-pick-track") => "Izaberite stazu u Biblioteci",
        (_, "drive-pick-track") => "Pick a track in the Library",

        (Locale::De, "drive-here") => "Hier fahren",
        (Locale::Hu, "drive-here") => "Vezess itt",
        (Locale::SrLatn, "drive-here") => "Vozi ovde",
        (_, "drive-here") => "Drive here",

        (Locale::De, "drive-session") => "Sitzung",
        (Locale::Hu, "drive-session") => "Menet",
        (Locale::SrLatn, "drive-session") => "Sesija",
        (_, "drive-session") => "Session",

        (Locale::De, "drive-mode-practice") => "Training",
        (Locale::Hu, "drive-mode-practice") => "Gyakorlás",
        (Locale::SrLatn, "drive-mode-practice") => "Trening",
        (_, "drive-mode-practice") => "Practice",

        (Locale::De, "drive-mode-hotlap") => "Hotlap",
        (Locale::Hu, "drive-mode-hotlap") => "Hotlap",
        (Locale::SrLatn, "drive-mode-hotlap") => "Brzi krug",
        (_, "drive-mode-hotlap") => "Hotlap",

        (Locale::De, "drive-mode-race") => "Rennen",
        (Locale::Hu, "drive-mode-race") => "Verseny",
        (Locale::SrLatn, "drive-mode-race") => "Trka",
        (_, "drive-mode-race") => "Race",

        (Locale::De, "drive-laps") => "Runden",
        (Locale::Hu, "drive-laps") => "Körök",
        (Locale::SrLatn, "drive-laps") => "Krugovi",
        (_, "drive-laps") => "Laps",

        (Locale::De, "drive-opponents") => "KI-Gegner",
        (Locale::Hu, "drive-opponents") => "MI-ellenfelek",
        (Locale::SrLatn, "drive-opponents") => "AI protivnici",
        (_, "drive-opponents") => "AI opponents",

        (Locale::De, "drive-ai-level") => "KI-Stärke",
        (Locale::Hu, "drive-ai-level") => "MI erőssége",
        (Locale::SrLatn, "drive-ai-level") => "Jačina AI",
        (_, "drive-ai-level") => "AI strength",

        (Locale::De, "drive-conditions") => "Bedingungen",
        (Locale::Hu, "drive-conditions") => "Körülmények",
        (Locale::SrLatn, "drive-conditions") => "Uslovi",
        (_, "drive-conditions") => "Conditions",

        (Locale::De, "drive-time") => "Tageszeit",
        (Locale::Hu, "drive-time") => "Napszak",
        (Locale::SrLatn, "drive-time") => "Doba dana",
        (_, "drive-time") => "Time of day",

        (Locale::De, "drive-weather") => "Wetter",
        (Locale::Hu, "drive-weather") => "Időjárás",
        (Locale::SrLatn, "drive-weather") => "Vreme",
        (_, "drive-weather") => "Weather",

        (Locale::De, "drive-temp") => "Temperatur",
        (Locale::Hu, "drive-temp") => "Hőmérséklet",
        (Locale::SrLatn, "drive-temp") => "Temperatura",
        (_, "drive-temp") => "Temperature",

        (Locale::De, "drive-start") => "Fahren",
        (Locale::Hu, "drive-start") => "Vezetés",
        (Locale::SrLatn, "drive-start") => "Vozi",
        (_, "drive-start") => "Drive",

        (Locale::De, "drive-again") => "Erneut fahren",
        (Locale::Hu, "drive-again") => "Újra",
        (Locale::SrLatn, "drive-again") => "Vozi ponovo",
        (_, "drive-again") => "Drive again",

        (Locale::De, "drive-running") => "Assetto Corsa läuft",
        (Locale::Hu, "drive-running") => "Az Assetto Corsa fut",
        (Locale::SrLatn, "drive-running") => "Assetto Corsa je pokrenut",
        (_, "drive-running") => "Assetto Corsa is running",

        (Locale::De, "drive-running-body") => {
            "Dein Ergebnis erscheint hier, wenn du die Sitzung beendest."
        }
        (Locale::Hu, "drive-running-body") => {
            "Az eredményed itt jelenik meg, amikor kilépsz a menetből."
        }
        (Locale::SrLatn, "drive-running-body") => {
            "Rezultat će se pojaviti ovde kada izađete iz sesije."
        }
        (_, "drive-running-body") => "Your result will appear here when you exit the session.",

        (Locale::De, "drive-finished") => "Sitzung beendet",
        (Locale::Hu, "drive-finished") => "A menet véget ért",
        (Locale::SrLatn, "drive-finished") => "Sesija je završena",
        (_, "drive-finished") => "Session finished",

        (Locale::De, "drive-best-lap") => "Beste Runde {lap} · {laps} Runden gefahren",
        (Locale::Hu, "drive-best-lap") => "Legjobb kör {lap} · {laps} kör megtéve",
        (Locale::SrLatn, "drive-best-lap") => "Najbolji krug {lap} · {laps} krugova odvoženo",
        (_, "drive-best-lap") => "Best lap {lap} · {laps} laps driven",

        (Locale::De, "drive-no-valid-lap") => "Keine gültige Runde · {laps} Runden gefahren",
        (Locale::Hu, "drive-no-valid-lap") => "Nincs érvényes kör · {laps} kör megtéve",
        (Locale::SrLatn, "drive-no-valid-lap") => "Nema važećeg kruga · {laps} krugova odvoženo",
        (_, "drive-no-valid-lap") => "No valid lap · {laps} laps driven",

        (Locale::De, "drive-crashed") => {
            "Das Spiel wurde mit Code {code} beendet, bevor eine Runde abgeschlossen war."
        }
        (Locale::Hu, "drive-crashed") => {
            "A játék {code} kóddal kilépett, mielőtt egy kör is elkészült volna."
        }
        (Locale::SrLatn, "drive-crashed") => {
            "Igra se zatvorila sa kodom {code} pre završenog kruga."
        }
        (_, "drive-crashed") => "The game closed with exit code {code} before a lap was completed.",

        (Locale::De, "drive-failed") => "Assetto Corsa konnte nicht gestartet werden",
        (Locale::Hu, "drive-failed") => "Nem sikerült elindítani az Assetto Corsát",
        (Locale::SrLatn, "drive-failed") => "Pokretanje Assetto Corse nije uspelo",
        (_, "drive-failed") => "Couldn't start Assetto Corsa",

        (Locale::De, "drive-err-steam") => {
            "Steam läuft nicht. Starte Steam und drücke dann erneut auf Fahren."
        }
        (Locale::Hu, "drive-err-steam") => {
            "A Steam nem fut. Indítsd el a Steamet, majd nyomd meg újra a Vezetés gombot."
        }
        (Locale::SrLatn, "drive-err-steam") => {
            "Steam nije pokrenut. Pokrenite Steam, pa ponovo pritisnite Vozi."
        }
        (_, "drive-err-steam") => "Steam isn't running. Start Steam, then press Drive again.",

        (Locale::De, "drive-err-no-docs") => {
            "Der Assetto-Corsa-Dokumentenordner wurde nicht gefunden. Starte das Spiel einmal über Steam und versuche es erneut."
        }
        (Locale::Hu, "drive-err-no-docs") => {
            "Az Assetto Corsa Dokumentumok mappája nem található. Indítsd el egyszer a játékot a Steamből, majd próbáld újra."
        }
        (Locale::SrLatn, "drive-err-no-docs") => {
            "Fascikla Assetto Corsa u Dokumentima nije pronađena. Pokrenite igru jednom preko Steama, pa pokušajte ponovo."
        }
        (_, "drive-err-no-docs") => {
            "Assetto Corsa's Documents folder wasn't found. Start the game once from Steam, then try again."
        }

        (Locale::De, "drive-err-launch") => "Das Spiel konnte nicht gestartet werden.",
        (Locale::Hu, "drive-err-launch") => "A játékot nem sikerült elindítani.",
        (Locale::SrLatn, "drive-err-launch") => "Igru nije bilo moguće pokrenuti.",
        (_, "drive-err-launch") => "The game could not be started.",

        (Locale::De, "drive-err-unsupported") => {
            "Rennen aus Scrutineer zu starten geht vorerst nur unter Windows."
        }
        (Locale::Hu, "drive-err-unsupported") => {
            "A versenyindítás Scrutineerből egyelőre csak Windowson működik."
        }
        (Locale::SrLatn, "drive-err-unsupported") => {
            "Pokretanje trka iz Scrutineera za sada radi samo na Windowsu."
        }
        (_, "drive-err-unsupported") => "Starting races from Scrutineer is Windows-only for now.",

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
        "drive-title",
        "drive-car",
        "drive-track",
        "drive-change",
        "drive-pick-car",
        "drive-pick-track",
        "drive-here",
        "drive-session",
        "drive-mode-practice",
        "drive-mode-hotlap",
        "drive-mode-race",
        "drive-laps",
        "drive-opponents",
        "drive-ai-level",
        "drive-conditions",
        "drive-time",
        "drive-weather",
        "drive-temp",
        "drive-start",
        "drive-again",
        "drive-running",
        "drive-running-body",
        "drive-finished",
        "drive-best-lap",
        "drive-no-valid-lap",
        "drive-crashed",
        "drive-failed",
        "drive-err-steam",
        "drive-err-no-docs",
        "drive-err-launch",
        "drive-err-unsupported",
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

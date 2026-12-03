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

        (Locale::De, "drive-change-car") => "Auto wechseln",
        (Locale::Hu, "drive-change-car") => "Autó cseréje",
        (Locale::SrLatn, "drive-change-car") => "Promeni automobil",
        (_, "drive-change-car") => "Change car",

        (Locale::De, "drive-change-track") => "Strecke wechseln",
        (Locale::Hu, "drive-change-track") => "Pálya cseréje",
        (Locale::SrLatn, "drive-change-track") => "Promeni stazu",
        (_, "drive-change-track") => "Change track",

        (Locale::De, "drive-choose-car") => "Auto wählen",
        (Locale::Hu, "drive-choose-car") => "Válassz autót",
        (Locale::SrLatn, "drive-choose-car") => "Izaberi automobil",
        (_, "drive-choose-car") => "Choose a car",

        (Locale::De, "drive-choose-track") => "Strecke wählen",
        (Locale::Hu, "drive-choose-track") => "Válassz pályát",
        (Locale::SrLatn, "drive-choose-track") => "Izaberi stazu",
        (_, "drive-choose-track") => "Choose a track",

        (Locale::De, "drive-livery") => "Lackierung",
        (Locale::Hu, "drive-livery") => "Festés",
        (Locale::SrLatn, "drive-livery") => "Dizajn",
        (_, "drive-livery") => "Livery",

        (Locale::De, "drive-layout") => "Variante",
        (Locale::Hu, "drive-layout") => "Vonalvezetés",
        (Locale::SrLatn, "drive-layout") => "Konfiguracija",
        (_, "drive-layout") => "Layout",

        (Locale::De, "drive-mode-practice-desc") => "Freie Runden aus der Box",
        (Locale::Hu, "drive-mode-practice-desc") => "Szabad körök a boxból",
        (Locale::SrLatn, "drive-mode-practice-desc") => "Slobodni krugovi iz boksa",
        (_, "drive-mode-practice-desc") => "Free laps from the pits",

        (Locale::De, "drive-mode-hotlap-desc") => "Fliegende Runden auf leerer Strecke",
        (Locale::Hu, "drive-mode-hotlap-desc") => "Repülő körök üres pályán",
        (Locale::SrLatn, "drive-mode-hotlap-desc") => "Leteći krugovi na praznoj stazi",
        (_, "drive-mode-hotlap-desc") => "Flying laps on an empty track",

        (Locale::De, "drive-mode-race-desc") => "Start vom Grid gegen KI",
        (Locale::Hu, "drive-mode-race-desc") => "Rajt a rácsról MI ellen",
        (Locale::SrLatn, "drive-mode-race-desc") => "Start sa rešetke protiv AI",
        (_, "drive-mode-race-desc") => "Start from the grid against AI",

        (Locale::De, "drive-max") => "max. {n}",
        (Locale::Hu, "drive-max") => "max. {n}",
        (Locale::SrLatn, "drive-max") => "maks. {n}",
        (_, "drive-max") => "max {n}",

        (Locale::De, "drive-grip") => "Streckenzustand",
        (Locale::Hu, "drive-grip") => "Pályafelület",
        (Locale::SrLatn, "drive-grip") => "Stanje staze",
        (_, "drive-grip") => "Track surface",

        (Locale::De, "grip-optimum") => "Optimal",
        (Locale::Hu, "grip-optimum") => "Optimális",
        (Locale::SrLatn, "grip-optimum") => "Optimalno",
        (_, "grip-optimum") => "Optimum",

        (Locale::De, "grip-fast") => "Schnell",
        (Locale::Hu, "grip-fast") => "Gyors",
        (Locale::SrLatn, "grip-fast") => "Brzo",
        (_, "grip-fast") => "Fast",

        (Locale::De, "grip-green") => "Grün",
        (Locale::Hu, "grip-green") => "Zöld",
        (Locale::SrLatn, "grip-green") => "Zeleno",
        (_, "grip-green") => "Green",

        (Locale::De, "grip-slow") => "Langsam",
        (Locale::Hu, "grip-slow") => "Lassú",
        (Locale::SrLatn, "grip-slow") => "Sporo",
        (_, "grip-slow") => "Slow",

        (Locale::De, "grip-old") => "Alt",
        (Locale::Hu, "grip-old") => "Régi",
        (Locale::SrLatn, "grip-old") => "Staro",
        (_, "grip-old") => "Old",

        (Locale::De, "grip-dusty") => "Staubig",
        (Locale::Hu, "grip-dusty") => "Poros",
        (Locale::SrLatn, "grip-dusty") => "Prašnjavo",
        (_, "grip-dusty") => "Dusty",

        (Locale::De, "grip-optimum-desc") => {
            "Perfekter Grip ab der ersten Runde. Ideal für Hotlaps."
        }
        (Locale::Hu, "grip-optimum-desc") => "Tökéletes tapadás az első körtől. Hotlaphez ideális.",
        (Locale::SrLatn, "grip-optimum-desc") => {
            "Savršen grip od prvog kruga. Najbolje za brze krugove."
        }
        (_, "grip-optimum-desc") => "Perfect grip from the first lap. Best for hotlapping.",

        (Locale::De, "grip-fast-desc") => "Schon zu Beginn sehr griffig.",
        (Locale::Hu, "grip-fast-desc") => "Már az elején nagyon tapadós.",
        (Locale::SrLatn, "grip-fast-desc") => "Veoma dobar grip od početka.",
        (_, "grip-fast-desc") => "Very grippy right from the start.",

        (Locale::De, "grip-green-desc") => "Saubere Strecke, die mit jeder Runde besser wird.",
        (Locale::Hu, "grip-green-desc") => "Tiszta pálya, körről körre javul.",
        (Locale::SrLatn, "grip-green-desc") => "Čista staza koja se popravlja sa svakim krugom.",
        (_, "grip-green-desc") => "A clean track that improves with more laps.",

        (Locale::De, "grip-slow-desc") => "Langsame Strecke, die kaum besser wird.",
        (Locale::Hu, "grip-slow-desc") => "Lassú pálya, alig javul.",
        (Locale::SrLatn, "grip-slow-desc") => "Spora staza koja se malo popravlja.",
        (_, "grip-slow-desc") => "A slow track that does not improve much.",

        (Locale::De, "grip-old-desc") => "Alter Asphalt. Wenig Grip, der kaum besser wird.",
        (Locale::Hu, "grip-old-desc") => "Régi aszfalt. Gyenge tapadás, ami nem javul hamar.",
        (Locale::SrLatn, "grip-old-desc") => "Stari asfalt. Loš grip koji se neće brzo popraviti.",
        (_, "grip-old-desc") => "Old tarmac. Bad grip that will not get better soon.",

        (Locale::De, "grip-dusty-desc") => "Sehr rutschig, wird mit jeder Runde schnell besser.",
        (Locale::Hu, "grip-dusty-desc") => "Nagyon csúszós, körről körre gyorsan javul.",
        (Locale::SrLatn, "grip-dusty-desc") => "Veoma klizavo, brzo se popravlja sa krugovima.",
        (_, "grip-dusty-desc") => "Very slippery, improves fast with more laps.",

        (Locale::De, "time-dawn") => "Morgendämmerung",
        (Locale::Hu, "time-dawn") => "Hajnal",
        (Locale::SrLatn, "time-dawn") => "Zora",
        (_, "time-dawn") => "Dawn",

        (Locale::De, "time-morning") => "Morgen",
        (Locale::Hu, "time-morning") => "Reggel",
        (Locale::SrLatn, "time-morning") => "Jutro",
        (_, "time-morning") => "Morning",

        (Locale::De, "time-noon") => "Mittag",
        (Locale::Hu, "time-noon") => "Dél",
        (Locale::SrLatn, "time-noon") => "Podne",
        (_, "time-noon") => "Noon",

        (Locale::De, "time-afternoon") => "Nachmittag",
        (Locale::Hu, "time-afternoon") => "Délután",
        (Locale::SrLatn, "time-afternoon") => "Popodne",
        (_, "time-afternoon") => "Afternoon",

        (Locale::De, "time-golden") => "Goldene Stunde",
        (Locale::Hu, "time-golden") => "Aranyóra",
        (Locale::SrLatn, "time-golden") => "Zlatni sat",
        (_, "time-golden") => "Golden hour",

        (Locale::De, "time-dusk") => "Abenddämmerung",
        (Locale::Hu, "time-dusk") => "Alkonyat",
        (Locale::SrLatn, "time-dusk") => "Sumrak",
        (_, "time-dusk") => "Dusk",

        (Locale::De, "time-night") => "Nacht",
        (Locale::Hu, "time-night") => "Éjszaka",
        (Locale::SrLatn, "time-night") => "Noć",
        (_, "time-night") => "Night",

        (Locale::De, "drive-night-needs-csp") => "Nachtfahrten benötigen Custom Shaders Patch.",
        (Locale::Hu, "drive-night-needs-csp") => {
            "Az éjszakai vezetéshez Custom Shaders Patch kell."
        }
        (Locale::SrLatn, "drive-night-needs-csp") => "Noćna vožnja zahteva Custom Shaders Patch.",
        (_, "drive-night-needs-csp") => "Night driving needs Custom Shaders Patch.",

        (Locale::De, "drive-weather-engine") => "Wetter-Engine",
        (Locale::Hu, "drive-weather-engine") => "Időjárás-motor",
        (Locale::SrLatn, "drive-weather-engine") => "Sistem vremena",
        (_, "drive-weather-engine") => "Weather engine",

        (Locale::De, "drive-engine-pure") => "Pure",
        (Locale::Hu, "drive-engine-pure") => "Pure",
        (Locale::SrLatn, "drive-engine-pure") => "Pure",
        (_, "drive-engine-pure") => "Pure",

        (Locale::De, "drive-engine-csp") => "CSP-Standard",
        (Locale::Hu, "drive-engine-csp") => "CSP alap",
        (Locale::SrLatn, "drive-engine-csp") => "CSP standard",
        (_, "drive-engine-csp") => "CSP standard",

        (Locale::De, "drive-pure-hint") => "Pure: realistischer Himmel, Wolken und nasse Straßen.",
        (Locale::Hu, "drive-pure-hint") => "Pure: valósághű égbolt, felhők és nedves út.",
        (Locale::SrLatn, "drive-pure-hint") => "Pure: realistično nebo, oblaci i mokar put.",
        (_, "drive-pure-hint") => "Pure: realistic sky, clouds and wet roads.",

        (Locale::De, "drive-csp-hint") => {
            "Der in Custom Shaders Patch eingebaute Wetter-Controller."
        }
        (Locale::Hu, "drive-csp-hint") => "A Custom Shaders Patch beépített időjárás-vezérlője.",
        (Locale::SrLatn, "drive-csp-hint") => {
            "Ugrađeni kontroler vremena iz Custom Shaders Patch-a."
        }
        (_, "drive-csp-hint") => "The weather controller built into Custom Shaders Patch.",

        (Locale::De, "drive-more-weather") => "Mehr Wetter",
        (Locale::Hu, "drive-more-weather") => "Több időjárás",
        (Locale::SrLatn, "drive-more-weather") => "Više vremenskih uslova",
        (_, "drive-more-weather") => "More weather",

        (Locale::De, "drive-less-weather") => "Weniger Optionen",
        (Locale::Hu, "drive-less-weather") => "Kevesebb lehetőség",
        (Locale::SrLatn, "drive-less-weather") => "Manje opcija",
        (_, "drive-less-weather") => "Fewer options",

        (Locale::De, "drive-vanilla-weather") => {
            "Installiere Custom Shaders Patch für über 30 Wettertypen, Regen und Nachtfahrten."
        }
        (Locale::Hu, "drive-vanilla-weather") => {
            "Telepítsd a Custom Shaders Patch-et 30+ időjárásért, esőért és éjszakai vezetésért."
        }
        (Locale::SrLatn, "drive-vanilla-weather") => {
            "Instalirajte Custom Shaders Patch za 30+ vrsta vremena, kišu i noćnu vožnju."
        }
        (_, "drive-vanilla-weather") => {
            "Install Custom Shaders Patch for 30+ weather types, rain and night driving."
        }

        (Locale::De, "drive-air") => "Luft",
        (Locale::Hu, "drive-air") => "Levegő",
        (Locale::SrLatn, "drive-air") => "Vazduh",
        (_, "drive-air") => "Air",

        (Locale::De, "drive-road") => "Asphalt",
        (Locale::Hu, "drive-road") => "Aszfalt",
        (Locale::SrLatn, "drive-road") => "Asfalt",
        (_, "drive-road") => "Road",

        (Locale::De, "drive-road-hint") => "Die Asphalttemperatur folgt Tageszeit und Wetter.",
        (Locale::Hu, "drive-road-hint") => {
            "Az aszfalt hőmérséklete a napszakot és az időjárást követi."
        }
        (Locale::SrLatn, "drive-road-hint") => "Temperatura asfalta prati doba dana i vreme.",
        (_, "drive-road-hint") => "Road temperature follows the time of day and weather.",

        (Locale::De, "drive-search-cars") => "Autos suchen",
        (Locale::Hu, "drive-search-cars") => "Autók keresése",
        (Locale::SrLatn, "drive-search-cars") => "Pretraži automobile",
        (_, "drive-search-cars") => "Search cars",

        (Locale::De, "drive-search-tracks") => "Strecken suchen",
        (Locale::Hu, "drive-search-tracks") => "Pályák keresése",
        (Locale::SrLatn, "drive-search-tracks") => "Pretraži staze",
        (_, "drive-search-tracks") => "Search tracks",

        (Locale::De, "drive-scope-recent") => "Zuletzt",
        (Locale::Hu, "drive-scope-recent") => "Legutóbbi",
        (Locale::SrLatn, "drive-scope-recent") => "Nedavno",
        (_, "drive-scope-recent") => "Recent",

        (Locale::De, "drive-scope-favourites") => "Favoriten",
        (Locale::Hu, "drive-scope-favourites") => "Kedvencek",
        (Locale::SrLatn, "drive-scope-favourites") => "Omiljeno",
        (_, "drive-scope-favourites") => "Favourites",

        (Locale::De, "drive-scope-all") => "Alle",
        (Locale::Hu, "drive-scope-all") => "Összes",
        (Locale::SrLatn, "drive-scope-all") => "Sve",
        (_, "drive-scope-all") => "All",

        (Locale::De, "drive-no-results") => "Keine Treffer.",
        (Locale::Hu, "drive-no-results") => "Nincs találat.",
        (Locale::SrLatn, "drive-no-results") => "Nema rezultata.",
        (_, "drive-no-results") => "Nothing matches your search.",

        (Locale::De, "drive-enter-hint") => "Enter wählt den ersten Treffer · Esc schließt",
        (Locale::Hu, "drive-enter-hint") => "Enter: első találat · Esc: bezárás",
        (Locale::SrLatn, "drive-enter-hint") => "Enter bira prvi rezultat · Esc zatvara",
        (_, "drive-enter-hint") => "Enter picks the first result · Esc closes",

        (Locale::De, "drive-repeat-last") => "Letzte wiederholen",
        (Locale::Hu, "drive-repeat-last") => "Előző ismétlése",
        (Locale::SrLatn, "drive-repeat-last") => "Ponovi poslednju",
        (_, "drive-repeat-last") => "Repeat last",

        (Locale::De, "drive-in-game") => "Im Spiel…",
        (Locale::Hu, "drive-in-game") => "Játékban…",
        (Locale::SrLatn, "drive-in-game") => "U igri…",
        (_, "drive-in-game") => "In game…",

        (Locale::De, "drive-enter-to-drive") => "Enter",
        (Locale::Hu, "drive-enter-to-drive") => "Enter",
        (Locale::SrLatn, "drive-enter-to-drive") => "Enter",
        (_, "drive-enter-to-drive") => "Enter",

        (Locale::De, "drive-layouts-n") => "{n} Varianten",
        (Locale::Hu, "drive-layouts-n") => "{n} vonalvezetés",
        (Locale::SrLatn, "drive-layouts-n") => "{n} konfiguracija",
        (_, "drive-layouts-n") => "{n} layouts",

        (Locale::De, "drive-pits-n") => "{n} Boxen",
        (Locale::Hu, "drive-pits-n") => "{n} boxhely",
        (Locale::SrLatn, "drive-pits-n") => "{n} boksova",
        (_, "drive-pits-n") => "{n} pit boxes",

        (Locale::De, "wx-group-dry") => "Trocken",
        (Locale::Hu, "wx-group-dry") => "Száraz",
        (Locale::SrLatn, "wx-group-dry") => "Suvo",
        (_, "wx-group-dry") => "Dry",

        (Locale::De, "wx-group-visibility") => "Sicht",
        (Locale::Hu, "wx-group-visibility") => "Látótávolság",
        (Locale::SrLatn, "wx-group-visibility") => "Vidljivost",
        (_, "wx-group-visibility") => "Visibility",

        (Locale::De, "wx-group-rain") => "Regen",
        (Locale::Hu, "wx-group-rain") => "Eső",
        (Locale::SrLatn, "wx-group-rain") => "Kiša",
        (_, "wx-group-rain") => "Rain",

        (Locale::De, "wx-group-storm") => "Sturm",
        (Locale::Hu, "wx-group-storm") => "Vihar",
        (Locale::SrLatn, "wx-group-storm") => "Oluja",
        (_, "wx-group-storm") => "Storm",

        (Locale::De, "wx-group-winter") => "Winter",
        (Locale::Hu, "wx-group-winter") => "Tél",
        (Locale::SrLatn, "wx-group-winter") => "Zima",
        (_, "wx-group-winter") => "Winter",

        (Locale::De, "wx-clear") => "Klar",
        (Locale::Hu, "wx-clear") => "Tiszta",
        (Locale::SrLatn, "wx-clear") => "Vedro",
        (_, "wx-clear") => "Clear",

        (Locale::De, "wx-few-clouds") => "Leicht bewölkt",
        (Locale::Hu, "wx-few-clouds") => "Kevés felhő",
        (Locale::SrLatn, "wx-few-clouds") => "Malo oblaka",
        (_, "wx-few-clouds") => "Few clouds",

        (Locale::De, "wx-scattered-clouds") => "Aufgelockert",
        (Locale::Hu, "wx-scattered-clouds") => "Szórt felhőzet",
        (Locale::SrLatn, "wx-scattered-clouds") => "Raštrkani oblaci",
        (_, "wx-scattered-clouds") => "Scattered clouds",

        (Locale::De, "wx-broken-clouds") => "Stark bewölkt",
        (Locale::Hu, "wx-broken-clouds") => "Szakadozott felhőzet",
        (Locale::SrLatn, "wx-broken-clouds") => "Isprekidani oblaci",
        (_, "wx-broken-clouds") => "Broken clouds",

        (Locale::De, "wx-overcast") => "Bedeckt",
        (Locale::Hu, "wx-overcast") => "Borult",
        (Locale::SrLatn, "wx-overcast") => "Oblačno",
        (_, "wx-overcast") => "Overcast",

        (Locale::De, "wx-windy") => "Windig",
        (Locale::Hu, "wx-windy") => "Szeles",
        (Locale::SrLatn, "wx-windy") => "Vetrovito",
        (_, "wx-windy") => "Windy",

        (Locale::De, "wx-hot") => "Heiß",
        (Locale::Hu, "wx-hot") => "Forró",
        (Locale::SrLatn, "wx-hot") => "Vrućina",
        (_, "wx-hot") => "Hot",

        (Locale::De, "wx-cold") => "Kalt",
        (Locale::Hu, "wx-cold") => "Hideg",
        (Locale::SrLatn, "wx-cold") => "Hladno",
        (_, "wx-cold") => "Cold",

        (Locale::De, "wx-mist") => "Dunst",
        (Locale::Hu, "wx-mist") => "Pára",
        (Locale::SrLatn, "wx-mist") => "Izmaglica",
        (_, "wx-mist") => "Mist",

        (Locale::De, "wx-fog") => "Nebel",
        (Locale::Hu, "wx-fog") => "Köd",
        (Locale::SrLatn, "wx-fog") => "Magla",
        (_, "wx-fog") => "Fog",

        (Locale::De, "wx-haze") => "Diesig",
        (Locale::Hu, "wx-haze") => "Párás",
        (Locale::SrLatn, "wx-haze") => "Sumaglica",
        (_, "wx-haze") => "Haze",

        (Locale::De, "wx-dust") => "Staub",
        (Locale::Hu, "wx-dust") => "Por",
        (Locale::SrLatn, "wx-dust") => "Prašina",
        (_, "wx-dust") => "Dust",

        (Locale::De, "wx-sand") => "Sand",
        (Locale::Hu, "wx-sand") => "Homok",
        (Locale::SrLatn, "wx-sand") => "Pesak",
        (_, "wx-sand") => "Sand",

        (Locale::De, "wx-smoke") => "Rauch",
        (Locale::Hu, "wx-smoke") => "Füst",
        (Locale::SrLatn, "wx-smoke") => "Dim",
        (_, "wx-smoke") => "Smoke",

        (Locale::De, "wx-light-drizzle") => "Leichter Niesel",
        (Locale::Hu, "wx-light-drizzle") => "Enyhe szitálás",
        (Locale::SrLatn, "wx-light-drizzle") => "Slaba rosulja",
        (_, "wx-light-drizzle") => "Light drizzle",

        (Locale::De, "wx-drizzle") => "Nieselregen",
        (Locale::Hu, "wx-drizzle") => "Szitálás",
        (Locale::SrLatn, "wx-drizzle") => "Rosulja",
        (_, "wx-drizzle") => "Drizzle",

        (Locale::De, "wx-heavy-drizzle") => "Starker Niesel",
        (Locale::Hu, "wx-heavy-drizzle") => "Erős szitálás",
        (Locale::SrLatn, "wx-heavy-drizzle") => "Jaka rosulja",
        (_, "wx-heavy-drizzle") => "Heavy drizzle",

        (Locale::De, "wx-light-rain") => "Leichter Regen",
        (Locale::Hu, "wx-light-rain") => "Gyenge eső",
        (Locale::SrLatn, "wx-light-rain") => "Slaba kiša",
        (_, "wx-light-rain") => "Light rain",

        (Locale::De, "wx-rain") => "Regen",
        (Locale::Hu, "wx-rain") => "Eső",
        (Locale::SrLatn, "wx-rain") => "Kiša",
        (_, "wx-rain") => "Rain",

        (Locale::De, "wx-heavy-rain") => "Starkregen",
        (Locale::Hu, "wx-heavy-rain") => "Heves eső",
        (Locale::SrLatn, "wx-heavy-rain") => "Jaka kiša",
        (_, "wx-heavy-rain") => "Heavy rain",

        (Locale::De, "wx-light-thunderstorm") => "Leichtes Gewitter",
        (Locale::Hu, "wx-light-thunderstorm") => "Gyenge zivatar",
        (Locale::SrLatn, "wx-light-thunderstorm") => "Slaba grmljavina",
        (_, "wx-light-thunderstorm") => "Light thunderstorm",

        (Locale::De, "wx-thunderstorm") => "Gewitter",
        (Locale::Hu, "wx-thunderstorm") => "Zivatar",
        (Locale::SrLatn, "wx-thunderstorm") => "Grmljavina",
        (_, "wx-thunderstorm") => "Thunderstorm",

        (Locale::De, "wx-heavy-thunderstorm") => "Schweres Gewitter",
        (Locale::Hu, "wx-heavy-thunderstorm") => "Heves zivatar",
        (Locale::SrLatn, "wx-heavy-thunderstorm") => "Jaka grmljavina",
        (_, "wx-heavy-thunderstorm") => "Heavy thunderstorm",

        (Locale::De, "wx-squalls") => "Böen",
        (Locale::Hu, "wx-squalls") => "Szélrohamok",
        (Locale::SrLatn, "wx-squalls") => "Udari vetra",
        (_, "wx-squalls") => "Squalls",

        (Locale::De, "wx-tornado") => "Tornado",
        (Locale::Hu, "wx-tornado") => "Tornádó",
        (Locale::SrLatn, "wx-tornado") => "Tornado",
        (_, "wx-tornado") => "Tornado",

        (Locale::De, "wx-hurricane") => "Hurrikan",
        (Locale::Hu, "wx-hurricane") => "Hurrikán",
        (Locale::SrLatn, "wx-hurricane") => "Uragan",
        (_, "wx-hurricane") => "Hurricane",

        (Locale::De, "wx-hail") => "Hagel",
        (Locale::Hu, "wx-hail") => "Jégeső",
        (Locale::SrLatn, "wx-hail") => "Grad",
        (_, "wx-hail") => "Hail",

        (Locale::De, "wx-light-snow") => "Leichter Schnee",
        (Locale::Hu, "wx-light-snow") => "Gyenge havazás",
        (Locale::SrLatn, "wx-light-snow") => "Slab sneg",
        (_, "wx-light-snow") => "Light snow",

        (Locale::De, "wx-snow") => "Schnee",
        (Locale::Hu, "wx-snow") => "Havazás",
        (Locale::SrLatn, "wx-snow") => "Sneg",
        (_, "wx-snow") => "Snow",

        (Locale::De, "wx-heavy-snow") => "Starker Schnee",
        (Locale::Hu, "wx-heavy-snow") => "Erős havazás",
        (Locale::SrLatn, "wx-heavy-snow") => "Jak sneg",
        (_, "wx-heavy-snow") => "Heavy snow",

        (Locale::De, "wx-light-sleet") => "Leichter Schneeregen",
        (Locale::Hu, "wx-light-sleet") => "Gyenge havas eső",
        (Locale::SrLatn, "wx-light-sleet") => "Slaba susnežica",
        (_, "wx-light-sleet") => "Light sleet",

        (Locale::De, "wx-sleet") => "Schneeregen",
        (Locale::Hu, "wx-sleet") => "Havas eső",
        (Locale::SrLatn, "wx-sleet") => "Susnežica",
        (_, "wx-sleet") => "Sleet",

        (Locale::De, "wx-heavy-sleet") => "Starker Schneeregen",
        (Locale::Hu, "wx-heavy-sleet") => "Erős havas eső",
        (Locale::SrLatn, "wx-heavy-sleet") => "Jaka susnežica",
        (_, "wx-heavy-sleet") => "Heavy sleet",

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
        "drive-change-car",
        "drive-change-track",
        "drive-choose-car",
        "drive-choose-track",
        "drive-livery",
        "drive-layout",
        "drive-mode-practice-desc",
        "drive-mode-hotlap-desc",
        "drive-mode-race-desc",
        "drive-max",
        "drive-grip",
        "grip-optimum",
        "grip-fast",
        "grip-green",
        "grip-slow",
        "grip-old",
        "grip-dusty",
        "grip-optimum-desc",
        "grip-fast-desc",
        "grip-green-desc",
        "grip-slow-desc",
        "grip-old-desc",
        "grip-dusty-desc",
        "time-dawn",
        "time-morning",
        "time-noon",
        "time-afternoon",
        "time-golden",
        "time-dusk",
        "time-night",
        "drive-night-needs-csp",
        "drive-weather-engine",
        "drive-engine-pure",
        "drive-engine-csp",
        "drive-pure-hint",
        "drive-csp-hint",
        "drive-more-weather",
        "drive-less-weather",
        "drive-vanilla-weather",
        "drive-air",
        "drive-road",
        "drive-road-hint",
        "drive-search-cars",
        "drive-search-tracks",
        "drive-scope-recent",
        "drive-scope-favourites",
        "drive-scope-all",
        "drive-no-results",
        "drive-enter-hint",
        "drive-repeat-last",
        "drive-in-game",
        "drive-enter-to-drive",
        "drive-layouts-n",
        "drive-pits-n",
        "wx-group-dry",
        "wx-group-visibility",
        "wx-group-rain",
        "wx-group-storm",
        "wx-group-winter",
        "wx-clear",
        "wx-few-clouds",
        "wx-scattered-clouds",
        "wx-broken-clouds",
        "wx-overcast",
        "wx-windy",
        "wx-hot",
        "wx-cold",
        "wx-mist",
        "wx-fog",
        "wx-haze",
        "wx-dust",
        "wx-sand",
        "wx-smoke",
        "wx-light-drizzle",
        "wx-drizzle",
        "wx-heavy-drizzle",
        "wx-light-rain",
        "wx-rain",
        "wx-heavy-rain",
        "wx-light-thunderstorm",
        "wx-thunderstorm",
        "wx-heavy-thunderstorm",
        "wx-squalls",
        "wx-tornado",
        "wx-hurricane",
        "wx-hail",
        "wx-light-snow",
        "wx-snow",
        "wx-heavy-snow",
        "wx-light-sleet",
        "wx-sleet",
        "wx-heavy-sleet",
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

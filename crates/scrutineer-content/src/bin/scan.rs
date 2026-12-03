use std::path::PathBuf;
use std::process::ExitCode;

use scrutineer_content::{scan_library, scan_library_cached, scan_library_sequential};
use scrutineer_paths::AcPaths;

fn main() -> ExitCode {
    let paths = match std::env::args().nth(1) {
        Some(arg) => match AcPaths::from_install_dir(PathBuf::from(&arg)) {
            Some(p) => p,
            None => {
                eprintln!("Not a valid Assetto Corsa folder (missing content/): {arg}");
                return ExitCode::FAILURE;
            }
        },
        None => match AcPaths::detect() {
            Some(p) => p,
            None => {
                eprintln!(
                    "Could not auto-detect Assetto Corsa. Pass the install folder as an argument."
                );
                return ExitCode::FAILURE;
            }
        },
    };

    println!("Assetto Corsa: {}", paths.install_dir.display());
    if let Some(docs) = paths.documents_dir() {
        println!("Documents:     {}", docs.display());
    }

    let seq = scan_library_sequential(&paths);
    let par = scan_library(&paths);

    // Cold vs warm SQLite cache benchmark in a fresh temp DB.
    let cache_db = std::env::temp_dir().join("scrutineer_scan_bench.sqlite");
    let _ = std::fs::remove_file(&cache_db);
    let cold_cached = scan_library_cached(&paths, &cache_db);
    let warm_cached = scan_library_cached(&paths, &cache_db);
    let _ = std::fs::remove_file(&cache_db);

    let skins: usize = par.cars.iter().map(|c| c.skins.len()).sum();
    let layouts: usize = par.tracks.iter().map(|t| t.layouts.len()).sum();

    println!(
        "Found {} cars ({} skins) and {} tracks ({} layouts)",
        par.cars.len(),
        skins,
        par.tracks.len(),
        layouts
    );
    println!(
        "Scan time:  sequential {:.1} ms | parallel {:.1} ms ({:.2}x)",
        seq.elapsed.as_secs_f64() * 1000.0,
        par.elapsed.as_secs_f64() * 1000.0,
        seq.elapsed.as_secs_f64() / par.elapsed.as_secs_f64().max(1e-6),
    );
    println!(
        "SQLite DB:  cold {:.1} ms ({} hits) | warm {:.1} ms ({} hits)",
        cold_cached.elapsed.as_secs_f64() * 1000.0,
        cold_cached.cache_hits,
        warm_cached.elapsed.as_secs_f64() * 1000.0,
        warm_cached.cache_hits,
    );

    if !par.warnings.is_empty() {
        println!("Warnings ({}):", par.warnings.len());
        for w in par.warnings.iter().take(15) {
            println!("  - {w}");
        }
        if par.warnings.len() > 15 {
            println!("  ... and {} more", par.warnings.len() - 15);
        }
    }

    ExitCode::SUCCESS
}

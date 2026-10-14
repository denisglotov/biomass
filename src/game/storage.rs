#[cfg(not(target_arch = "wasm32"))]
fn get_save_file_paths() -> Vec<std::path::PathBuf> {
    let mut paths = Vec::new();

    #[cfg(target_os = "android")]
    {
        let android_files = std::path::PathBuf::from("/data/data/org.dymka.biomass/files");
        if std::fs::create_dir_all(&android_files).is_ok() {
            paths.push(android_files.join("biomass_save.txt"));
        }
        paths.push(std::path::PathBuf::from(
            "/data/data/org.dymka.biomass/biomass_save.txt",
        ));
    }

    let home = std::env::var("HOME")
        .or_else(|_| std::env::var("USERPROFILE"))
        .or_else(|_| std::env::var("APPDATA"));
    if let Ok(home) = home {
        let home_path = std::path::PathBuf::from(home);
        paths.push(home_path.join(".biomass_save.txt"));
    }

    paths.push(std::env::temp_dir().join("biomass_save.txt"));
    paths.push(std::path::PathBuf::from("biomass_save.txt"));

    paths
}

#[cfg(target_arch = "wasm32")]
#[link(wasm_import_module = "env")]
extern "C" {
    /// Store a value to localStorage. Returns 1 on success, 0 on failure.
    fn storage_save(value: i32) -> i32;
    /// Load a value from localStorage. Returns -1 if not found or on error.
    fn storage_load() -> i32;
}

pub fn save_last_level_reached(level_idx: usize) {
    let current_highest = load_last_level_reached();
    let highest = level_idx.max(current_highest);

    #[cfg(not(target_arch = "wasm32"))]
    {
        for path in get_save_file_paths() {
            if std::fs::write(&path, highest.to_string()).is_ok() {
                break;
            }
        }
    }

    #[cfg(target_arch = "wasm32")]
    unsafe {
        storage_save(highest as i32);
    }
}

pub fn load_last_level_reached() -> usize {
    #[cfg(not(target_arch = "wasm32"))]
    {
        for path in get_save_file_paths() {
            if let Ok(content) = std::fs::read_to_string(&path) {
                if let Ok(idx) = content.trim().parse::<usize>() {
                    return idx;
                }
            }
        }
        0
    }

    #[cfg(target_arch = "wasm32")]
    {
        let val = unsafe { storage_load() };
        if val >= 0 {
            val as usize
        } else {
            0
        }
    }
}

//! Platform helpers: single-instance guard, native titlebar dark/light sync, and folder picker.

use std::path::{Path, PathBuf};

/// Keeps a process-wide single-instance lock alive until dropped.
pub struct SingleInstanceGuard {
    #[cfg(windows)]
    handle: *mut std::ffi::c_void,
    #[cfg(not(windows))]
    lock_path: PathBuf,
}

impl SingleInstanceGuard {
    /// Acquire the single-instance guard. Returns `None` if another Scrutineer instance is
    /// already running (after bringing its window to the foreground on Windows).
    pub fn acquire() -> Option<Self> {
        #[cfg(windows)]
        {
            use std::ptr::null_mut;

            const ERROR_ALREADY_EXISTS: u32 = 183;
            const SW_RESTORE: i32 = 9;

            let name = wide_null("Local\\ScrutineerSingleInstance");
            // SAFETY: Standard Win32 mutex creation with valid null-terminated UTF-16 string.
            let handle = unsafe { CreateMutexW(null_mut(), 0, name.as_ptr()) };
            if handle.is_null() {
                // Fail open rather than blocking launch if OS call fails unexpectedly.
                return Some(Self { handle });
            }
            // SAFETY: Immediately inspect thread-local last error from CreateMutexW.
            let err = unsafe { GetLastError() };
            if err == ERROR_ALREADY_EXISTS {
                let title = wide_null("Scrutineer");
                // SAFETY: Valid null-terminated UTF-16 title string; handles null HWND safely.
                unsafe {
                    let hwnd = FindWindowW(std::ptr::null(), title.as_ptr());
                    if !hwnd.is_null() {
                        ShowWindow(hwnd, SW_RESTORE);
                        SetForegroundWindow(hwnd);
                    }
                    CloseHandle(handle);
                }
                return None;
            }
            Some(Self { handle })
        }

        #[cfg(not(windows))]
        {
            let lock_path = std::env::temp_dir().join("scrutineer.instance.lock");
            if let Ok(existing) = std::fs::read_to_string(&lock_path)
                && let Ok(pid) = existing.trim().parse::<u32>()
                && Path::new(&format!("/proc/{pid}")).exists()
            {
                return None;
            }
            let _ = std::fs::write(&lock_path, std::process::id().to_string());
            Some(Self { lock_path })
        }
    }
}

impl Drop for SingleInstanceGuard {
    fn drop(&mut self) {
        #[cfg(windows)]
        if !self.handle.is_null() {
            // SAFETY: Handle was returned by CreateMutexW and owned exclusively by this guard.
            unsafe {
                CloseHandle(self.handle);
            }
        }
        #[cfg(not(windows))]
        {
            let _ = std::fs::remove_file(&self.lock_path);
        }
    }
}

/// Sync the native Windows titlebar dark/light chrome with the active Scrutineer theme.
pub fn sync_titlebar_theme(dark: bool) {
    #[cfg(windows)]
    {
        const DWMWA_USE_IMMERSIVE_DARK_MODE: u32 = 20;
        const DWMWA_USE_IMMERSIVE_DARK_MODE_OLD: u32 = 19;
        const SWP_NOSIZE: u32 = 0x0001;
        const SWP_NOMOVE: u32 = 0x0002;
        const SWP_NOZORDER: u32 = 0x0004;
        const SWP_FRAMECHANGED: u32 = 0x0020;

        let title = wide_null("Scrutineer");
        let val: i32 = i32::from(dark);
        // SAFETY: Standard Win32 DWM attribute call on our own window handle.
        unsafe {
            let hwnd = FindWindowW(std::ptr::null(), title.as_ptr());
            if hwnd.is_null() {
                return;
            }
            let hr = DwmSetWindowAttribute(
                hwnd,
                DWMWA_USE_IMMERSIVE_DARK_MODE,
                (&val as *const i32).cast(),
                std::mem::size_of::<i32>() as u32,
            );
            if hr != 0 {
                let _ = DwmSetWindowAttribute(
                    hwnd,
                    DWMWA_USE_IMMERSIVE_DARK_MODE_OLD,
                    (&val as *const i32).cast(),
                    std::mem::size_of::<i32>() as u32,
                );
            }
            SetWindowPos(
                hwnd,
                std::ptr::null_mut(),
                0,
                0,
                0,
                0,
                SWP_NOMOVE | SWP_NOSIZE | SWP_NOZORDER | SWP_FRAMECHANGED,
            );
        }
    }
    #[cfg(not(windows))]
    {
        let _ = dark;
    }
}

/// Open a native OS folder picker dialog (call on a background thread, never the UI thread).
pub fn pick_folder_dialog(initial: Option<&Path>) -> Option<PathBuf> {
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        use std::process::Command;

        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        let init_line = initial
            .filter(|p| p.is_dir())
            .map(|p| {
                let escaped = p.to_string_lossy().replace('\'', "''");
                format!("$d.SelectedPath = '{escaped}';")
            })
            .unwrap_or_default();
        let script = format!(
            "Add-Type -AssemblyName System.Windows.Forms; \
             $d = New-Object System.Windows.Forms.FolderBrowserDialog; \
             $d.Description = 'Select Assetto Corsa install folder'; \
             $d.UseDescriptionForTitle = $true; \
             $d.ShowNewFolderButton = $false; \
             {init_line} \
             if ($d.ShowDialog() -eq [System.Windows.Forms.DialogResult]::OK) {{ [Console]::Out.Write($d.SelectedPath) }}"
        );
        let out = Command::new("powershell")
            .args(["-NoProfile", "-NonInteractive", "-STA", "-Command", &script])
            .creation_flags(CREATE_NO_WINDOW)
            .output()
            .ok()?;
        if !out.status.success() {
            return None;
        }
        let picked = String::from_utf8_lossy(&out.stdout).trim().to_string();
        (!picked.is_empty()).then(|| PathBuf::from(picked))
    }

    #[cfg(not(windows))]
    {
        use std::process::Command;

        let mut zenity = Command::new("zenity");
        zenity.args([
            "--file-selection",
            "--directory",
            "--title=Select Assetto Corsa install folder",
        ]);
        if let Some(dir) = initial.filter(|p| p.is_dir()) {
            zenity.arg(format!("--filename={}/", dir.display()));
        }
        match zenity.output() {
            Ok(out) => {
                if !out.status.success() {
                    return None;
                }
                let picked = String::from_utf8_lossy(&out.stdout).trim().to_string();
                return (!picked.is_empty()).then(|| PathBuf::from(picked));
            }
            Err(_) => {
                // Fall back to KDE's `kdialog` (default on SteamOS / Steam Deck & KDE Plasma).
                let start = initial
                    .filter(|p| p.is_dir())
                    .map(|p| p.to_path_buf())
                    .or_else(|| std::env::var_os("HOME").map(PathBuf::from))
                    .unwrap_or_else(|| PathBuf::from("/"));
                let out = Command::new("kdialog")
                    .arg("--getexistingdirectory")
                    .arg(start)
                    .args(["--title", "Select Assetto Corsa install folder"])
                    .output()
                    .ok()?;
                if !out.status.success() {
                    return None;
                }
                let picked = String::from_utf8_lossy(&out.stdout).trim().to_string();
                (!picked.is_empty()).then(|| PathBuf::from(picked))
            }
        }
    }
}

#[cfg(windows)]
fn wide_null(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}

#[cfg(windows)]
#[link(name = "kernel32")]
unsafe extern "system" {
    fn CreateMutexW(
        lp_mutex_attributes: *mut std::ffi::c_void,
        b_initial_owner: i32,
        lp_name: *const u16,
    ) -> *mut std::ffi::c_void;
    fn GetLastError() -> u32;
    fn CloseHandle(h_object: *mut std::ffi::c_void) -> i32;
}

#[cfg(windows)]
#[link(name = "user32")]
unsafe extern "system" {
    fn FindWindowW(lp_class_name: *const u16, lp_window_name: *const u16) -> *mut std::ffi::c_void;
    fn ShowWindow(h_wnd: *mut std::ffi::c_void, n_cmd_show: i32) -> i32;
    fn SetForegroundWindow(h_wnd: *mut std::ffi::c_void) -> i32;
    fn SetWindowPos(
        h_wnd: *mut std::ffi::c_void,
        h_wnd_insert_after: *mut std::ffi::c_void,
        x: i32,
        y: i32,
        cx: i32,
        cy: i32,
        u_flags: u32,
    ) -> i32;
}

#[cfg(windows)]
#[link(name = "dwmapi")]
unsafe extern "system" {
    fn DwmSetWindowAttribute(
        hwnd: *mut std::ffi::c_void,
        dw_attribute: u32,
        pv_attribute: *const std::ffi::c_void,
        cb_attribute: u32,
    ) -> i32;
}

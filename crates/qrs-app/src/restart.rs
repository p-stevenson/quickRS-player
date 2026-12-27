//! Starting quickRS again (a backup restored, or a new dev build swapped in), and opening a web page.

use std::path::{Path, PathBuf};
#[cfg(not(windows))]
use std::time::Duration;

/// The folder beside the exe that lists the `.old` files a dev build's swap left (tools/dev-build.ps1).
const STAGING: &str = ".update";
const LEFTOVERS: &str = "leftovers.txt";

fn remove_any(p: &Path) -> std::io::Result<()> {
    if p.is_dir() {
        std::fs::remove_dir_all(p)
    } else {
        std::fs::remove_file(p)
    }
}

/// Every start: delete the `.old` files a dev build's swap left beside the exe. Ones still in use stay listed for the
/// start after.
pub fn cleanup_this() {
    if let Some(dir) = std::env::current_exe().ok().as_deref().and_then(Path::parent) {
        cleanup(dir);
    }
}

pub fn cleanup(install: &Path) {
    let staging = install.join(STAGING);
    if !staging.is_dir() {
        return;
    }
    let list = staging.join(LEFTOVERS);
    let still: Vec<String> = std::fs::read_to_string(&list)
        .unwrap_or_default()
        .lines()
        .filter(|l| !l.trim().is_empty())
        .filter(|l| {
            let p = Path::new(l.trim());
            // (only `.old` files in the install folder, whatever the list says)
            let ours = p.starts_with(install) && p.to_string_lossy().ends_with(".old");
            ours && p.exists() && remove_any(p).is_err()
        })
        .map(str::to_string)
        .collect();
    if still.is_empty() {
        let _ = std::fs::remove_dir_all(&staging);
    } else {
        let _ = std::fs::write(&list, still.join("\n"));
    }
}

/// Start the app again; it waits for this one to close (`--after-update <pid>`).
pub fn relaunch() -> std::io::Result<()> {
    let pid = std::process::id().to_string();
    let exe = std::env::current_exe()?;
    // (macOS: the bundle the exe is in, quickRS.app/Contents/MacOS/quickrs, through `open`)
    if cfg!(target_os = "macos")
        && let Some(bundle) = exe
            .ancestors()
            .find(|a| a.extension().is_some_and(|e| e == "app"))
    {
        std::process::Command::new("open")
            .arg("-n")
            .arg(bundle)
            .args(["--args", "--after-update", &pid])
            .spawn()?;
        return Ok(());
    }
    // (the path it was started from, where a new exe now is; never the renamed old one)
    let exe = match exe.to_str().and_then(|s| s.strip_suffix(".old")) {
        Some(s) => PathBuf::from(s),
        None => exe,
    };
    std::process::Command::new(exe)
        .args(["--after-update", &pid])
        .spawn()?;
    Ok(())
}

/// The new app's first step: wait (at most 15 s) for the old one to have closed, so the sound devices and files are
/// free.
pub fn wait_for_exit(pid: u32) {
    #[cfg(windows)]
    unsafe {
        use windows::Win32::Foundation::CloseHandle;
        use windows::Win32::System::Threading::{OpenProcess, PROCESS_SYNCHRONIZE, WaitForSingleObject};
        if let Ok(h) = OpenProcess(PROCESS_SYNCHRONIZE, false, pid) {
            WaitForSingleObject(h, 15_000);
            let _ = CloseHandle(h);
        }
    }
    #[cfg(not(windows))]
    {
        let alive = || {
            std::process::Command::new("kill")
                .args(["-0", &pid.to_string()])
                .stderr(std::process::Stdio::null())
                .status()
                .is_ok_and(|s| s.success())
        };
        let t0 = std::time::Instant::now();
        while alive() && t0.elapsed() < Duration::from_secs(15) {
            std::thread::sleep(Duration::from_millis(100));
        }
    }
}

/// Open a web page in the default browser: https addresses only (P54.13: never a file or another protocol, even
/// if an answer from the network named one). Windows asks the shell for the browser (`ShellExecuteW`, on a thread
/// of its own), not rundll32.
pub fn open_url(url: &str) {
    if crate::drive::intercept_url(url) {
        return;
    }
    if !url.starts_with("https://") || url.chars().any(|c| c.is_control() || c == '"') {
        crate::applog::write(&format!("not opened (not an https address): {url}"));
        return;
    }
    #[cfg(windows)]
    let r: std::io::Result<()> = {
        let url = url.to_string();
        std::thread::Builder::new()
            .name("open-url".into())
            .spawn(move || {
                use windows::Win32::System::Com::{
                    COINIT_APARTMENTTHREADED, COINIT_DISABLE_OLE1DDE, CoInitializeEx,
                };
                use windows::Win32::UI::Shell::ShellExecuteW;
                use windows::Win32::UI::WindowsAndMessaging::SW_SHOWNORMAL;
                use windows::core::{HSTRING, w};
                // SAFETY: plain Win32 calls with strings that live across them; COM is set up for the shell on this
                // thread first, as ShellExecute asks.
                let h = unsafe {
                    let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED | COINIT_DISABLE_OLE1DDE);
                    ShellExecuteW(
                        None,
                        w!("open"),
                        &HSTRING::from(url.as_str()),
                        None,
                        None,
                        SW_SHOWNORMAL,
                    )
                };
                // (32 or below is an error code)
                if h.0 as isize <= 32 {
                    crate::applog::write(&format!("couldn't open {url} (shell error {})", h.0 as isize));
                }
            })
            .map(|_| ())
    };
    #[cfg(target_os = "macos")]
    let r = std::process::Command::new("open").arg(url).spawn();
    #[cfg(not(any(windows, target_os = "macos")))]
    let r = std::process::Command::new("xdg-open").arg(url).spawn();
    if let Err(e) = r {
        crate::applog::write(&format!("couldn't open {url}: {e}"));
    }
}

//! Steamworks runs in a child process so app identity and Steam initialization stay isolated.
use anyhow::{Context, Result, bail, ensure};
use std::ffi::{c_char, c_void};
use std::path::{Path, PathBuf};
use std::process::Command;

fn library_path(game: &Path) -> Result<PathBuf> {
    let name = if cfg!(windows) { "steam_api64.dll" } else { "libsteam_api.so" };
    [game.join("projectzomboid/natives"), game.join("natives"), game.to_path_buf()]
        .into_iter()
        .map(|dir| dir.join(name))
        .find(|path| path.is_file())
        .context("Steamworks library not found in the configured Project Zomboid installation")
}

pub fn read(game: &Path) -> Result<Vec<u64>> {
    let library = library_path(game)?;
    let mut command = Command::new(std::env::current_exe()?);
    command.arg("--steam-subscriptions-helper").arg(library)
        .env("SteamAppId", "108600").env("SteamGameId", "108600");
    crate::platform::hide_window(&mut command);
    let output = command.output()?;
    if !output.status.success() {
        bail!("{}", String::from_utf8_lossy(&output.stderr).trim());
    }
    // Steam may emit its own startup diagnostics to stdout.
    let stdout = String::from_utf8(output.stdout)?;
    let json = stdout.lines().find_map(|line| line.strip_prefix("PZMM_SUBSCRIPTIONS="))
        .context("Steamworks returned no subscription list")?;
    Ok(serde_json::from_str(json)?)
}

pub fn helper(library: &Path) -> Result<Vec<u64>> {
    // The library comes from the selected game installation. The flat C ABI below
    // matches ISteamUGC v021, including the locally-disabled argument.
    unsafe {
        let library = libloading::Library::new(library)?;
        let init = library.get::<unsafe extern "C" fn(*mut c_char) -> i32>(b"SteamAPI_InitFlat")?;
        let shutdown = library.get::<unsafe extern "C" fn()>(b"SteamAPI_Shutdown")?;
        let ugc = library.get::<unsafe extern "C" fn() -> *mut c_void>(b"SteamAPI_SteamUGC_v021")?;
        let count = library.get::<unsafe extern "C" fn(*mut c_void, bool) -> u32>(
            b"SteamAPI_ISteamUGC_GetNumSubscribedItems")?;
        let items = library.get::<unsafe extern "C" fn(*mut c_void, *mut u64, u32, bool) -> u32>(
            b"SteamAPI_ISteamUGC_GetSubscribedItems")?;
        let mut error = [0 as c_char; 1024];
        let result = init(error.as_mut_ptr());
        if result != 0 {
            let message = std::ffi::CStr::from_ptr(error.as_ptr()).to_string_lossy();
            bail!("Steamworks initialization ({result}): {message}");
        }
        let result = (|| {
            let handle = ugc();
            ensure!(!handle.is_null(), "Steamworks UGC interface unavailable");
            for _ in 0..3 {
                let n = count(handle, true);
                ensure!(n <= 100_000, "Steamworks returned an invalid item count");
                if n == 0 {
                    return Ok(Vec::new());
                }
                let mut ids = vec![0; n as usize];
                let written = items(handle, ids.as_mut_ptr(), n, true);
                if written == n && count(handle, true) == n && ids.iter().all(|id| *id != 0) {
                    ids.sort_unstable();
                    ids.dedup();
                    return Ok(ids);
                }
            }
            bail!("Steam subscriptions changed during the query. Try again.")
        })();
        shutdown();
        result
    }
}

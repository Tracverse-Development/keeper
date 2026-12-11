//! Settings Keeper couldn't read are kept aside, never overwritten (FIX-0092).
/// The name a settings file that couldn't be read is kept under, beside the new one.
pub const SET_ASIDE_PREFIX: &str = "settings.json.bad-";

pub(super) fn set_aside(path: &std::path::Path, why: &str) {
    let aside = path.with_file_name(format!("{SET_ASIDE_PREFIX}{}", crate::kernel::time::now().format("%Y%m%d-%H%M%S")));
    match std::fs::rename(path, &aside) {
        Ok(()) => crate::kernel::log::error("settings", &format!("settings could not be read ({why}); kept aside as {}, starting fresh", aside.display())),
        Err(e) => crate::kernel::log::error("settings", &format!("settings could not be read ({why}) nor kept aside ({e})")),
    }
}

/// The settings files kept aside because they couldn't be read, newest first (file names only).
pub fn set_aside_files() -> Vec<String> {
    let mut names: Vec<String> = std::fs::read_dir(crate::kernel::paths::app_home()).into_iter().flatten().flatten()
        .filter_map(|e| e.file_name().into_string().ok())
        .filter(|n| n.starts_with(SET_ASIDE_PREFIX))
        .collect();
    names.sort_unstable_by(|a, b| b.cmp(a));
    names
}


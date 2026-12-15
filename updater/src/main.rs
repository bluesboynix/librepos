use std::fs;
use std::path::{Path, PathBuf};

const REPO: &str = "bluesboynix/librepos";
const ASSET: &str = "librepos.exe";
const TARGET: &str = "librepos.exe";

fn main() {
    if let Err(e) = run() {
        show_error(&e);
        std::process::exit(1);
    }
}

fn run() -> Result<(), String> {
    let dir = exe_dir()?;
    let target = dir.join(TARGET);
    let exists = target.exists();

    let prompt = if exists {
        format!(
            "{} already exists in:\n{}\n\nDownload the latest version and overwrite it?",
            TARGET,
            dir.display()
        )
    } else {
        format!(
            "{} was not found in:\n{}\n\nDownload it now?",
            TARGET,
            dir.display()
        )
    };

    if !confirm("LibrePOS Updater", &prompt) {
        return Ok(());
    }

    let url = format!(
        "https://github.com/{}/releases/latest/download/{}",
        REPO, ASSET
    );
    let tmp = dir.join(format!("{}.new", TARGET));

    download(&url, &tmp)?;

    if exists {
        let old = dir.join(format!("{}.old", TARGET));

        // Rename the existing exe out of the way. On Windows this fails
        // with "access denied" if librepos.exe is currently running —
        // which is exactly the check we want.
        fs::rename(&target, &old).map_err(|e| {
            let _ = fs::remove_file(&tmp);
            format!(
                "Could not replace {}.\n\nIs LibrePOS still running?\n\
                 Close it and try again.\n\n{}",
                TARGET, e
            )
        })?;

        if let Err(e) = fs::rename(&tmp, &target) {
            let _ = fs::rename(&old, &target); // restore on failure
            return Err(format!("Could not install the new version: {}", e));
        }

        let _ = fs::remove_file(&old);
    } else {
        fs::rename(&tmp, &target)
            .map_err(|e| format!("Could not install: {}", e))?;
    }

    show_info(
        "LibrePOS Updater",
        &format!(
            "{} updated successfully.\n\nYou can now start LibrePOS.",
            TARGET
        ),
    );
    Ok(())
}

fn exe_dir() -> Result<PathBuf, String> {
    std::env::current_exe()
        .map_err(|e| format!("cannot determine own path: {}", e))?
        .parent()
        .map(Path::to_path_buf)
        .ok_or_else(|| "cannot determine current directory".to_string())
}

fn download(url: &str, dest: &Path) -> Result<(), String> {
    let resp = ureq::get(url)
        .call()
        .map_err(|e| format!("Download failed: {}", e))?;

    let mut reader = resp.into_reader();
    let mut file = fs::File::create(dest)
        .map_err(|e| format!("cannot create {}: {}", dest.display(), e))?;

    std::io::copy(&mut reader, &mut file)
        .map_err(|e| format!("write failed: {}", e))?;

    Ok(())
}

fn confirm(title: &str, msg: &str) -> bool {
    rfd::MessageDialog::new()
        .set_title(title)
        .set_description(msg)
        .set_buttons(rfd::MessageButtons::YesNo)
        .show()
        == rfd::MessageDialogResult::Yes
}

fn show_info(title: &str, msg: &str) {
    rfd::MessageDialog::new()
        .set_title(title)
        .set_description(msg)
        .set_buttons(rfd::MessageButtons::Ok)
        .show();
}

fn show_error(msg: &str) {
    rfd::MessageDialog::new()
        .set_title("LibrePOS Updater")
        .set_description(msg)
        .set_level(rfd::MessageLevel::Error)
        .set_buttons(rfd::MessageButtons::Ok)
        .show();
}

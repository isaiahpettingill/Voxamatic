//! Release checks never send project data. Fetches run off the event thread.
use anyhow::{ensure, Result};
use semver::Version;
use serde::Deserialize;
use sha2::{Digest, Sha256};
use std::{
    io::{Read, Write},
    process::Command,
    sync::mpsc::{self, Receiver},
    time::Duration,
};
const API: &str = "https://api.github.com/repos/isaiahpettingill/Voxamatic/releases/latest";
const RELEASES: &str = "https://github.com/isaiahpettingill/Voxamatic/releases";
const FILE: &str = if cfg!(windows) {
    "Voxamatic-Setup-x64.exe"
} else {
    "Voxamatic-x86_64.AppImage"
};
pub const VERSION: &str = match option_env!("VOXAMATIC_VERSION") {
    Some(v) => v,
    None => env!("CARGO_PKG_VERSION"),
};
#[derive(Deserialize)]
struct Release {
    tag_name: String,
    assets: Vec<Asset>,
}
#[derive(Deserialize)]
struct Asset {
    name: String,
    size: u64,
    digest: Option<String>,
}
struct Update {
    tag: String,
    size: u64,
    digest: String,
}
fn select(data: &[u8], current: &str) -> Result<Option<Update>> {
    let release: Release = serde_json::from_slice(data)?;
    let tag = release.tag_name;
    let v = Version::parse(tag.strip_prefix('v').unwrap_or(""))?;
    if !v.pre.is_empty() || v <= Version::parse(current)? {
        return Ok(None);
    }
    let a = release
        .assets
        .into_iter()
        .find(|a| a.name == FILE)
        .ok_or_else(|| anyhow::anyhow!("Missing package"))?;
    ensure!(
        (1..=128 * 1024 * 1024).contains(&a.size),
        "Invalid release size"
    );
    let digest = a.digest.unwrap_or_default();
    ensure!(
        digest.len() == 71
            && digest.starts_with("sha256:")
            && digest[7..].bytes().all(|b| b.is_ascii_hexdigit()),
        "Missing release digest"
    );
    Ok(Some(Update {
        tag,
        size: a.size,
        digest,
    }))
}
fn fetch(url: &str, max: u64) -> Result<Vec<u8>> {
    let config = ureq::Agent::config_builder()
        .https_only(true)
        .timeout_global(Some(Duration::from_secs(90)))
        .build();
    let response = ureq::Agent::new_with_config(config)
        .get(url)
        .header("User-Agent", "Voxamatic-Updater")
        .call()?;
    let mut data = Vec::new();
    response
        .into_body()
        .into_reader()
        .take(max + 1)
        .read_to_end(&mut data)?;
    ensure!(data.len() as u64 <= max, "Oversized response");
    Ok(data)
}
fn verify(update: &Update, data: &[u8]) -> Result<()> {
    ensure!(
        data.len() as u64 == update.size
            && format!("sha256:{:x}", Sha256::digest(data)) == update.digest,
        "Package verification failed"
    );
    Ok(())
}
fn install(data: &[u8]) -> Result<()> {
    #[cfg(target_os = "linux")]
    {
        use std::os::unix::fs::PermissionsExt;
        let path = std::path::PathBuf::from(
            std::env::var_os("APPIMAGE")
                .ok_or_else(|| anyhow::anyhow!("Run the AppImage to install updates"))?,
        )
        .canonicalize()?;
        ensure!(data.get(8..11) == Some(&b"AI\x02"[..]), "Invalid AppImage");
        let dir = path.parent().unwrap();
        let mut file = tempfile::NamedTempFile::new_in(dir)?;
        file.write_all(data)?;
        file.as_file().sync_all()?;
        file.as_file()
            .set_permissions(std::fs::Permissions::from_mode(0o755))?;
        let backup = tempfile::tempdir_in(dir)?;
        let old = backup.path().join("old");
        std::fs::hard_link(&path, &old)?;
        drop(file.persist(&path)?);
        if let Err(e) = Command::new(&path)
            .args(std::env::args_os().skip(1))
            .env_remove("APPIMAGE")
            .env_remove("APPDIR")
            .spawn()
        {
            std::fs::rename(old, &path)?;
            return Err(e.into());
        }
    }
    #[cfg(windows)]
    {
        let mut file = tempfile::Builder::new().suffix(".exe").tempfile()?;
        file.write_all(data)?;
        file.as_file().sync_all()?;
        let path = file.into_temp_path().keep()?;
        let reopen = std::env::args_os()
            .nth(1)
            .map(std::path::PathBuf::from)
            .and_then(|p| p.canonicalize().ok())
            .unwrap_or_default();
        let dir = std::env::current_exe()?.parent().unwrap().to_owned();
        Command::new(path)
            .arg("/S")
            .arg("/UPDATE")
            .arg(format!("/D={}", dir.display()))
            .env("VOXAMATIC_REOPEN", reopen)
            .spawn()?;
    }
    Ok(())
}
enum Response {
    Checked(Option<Update>),
    Downloaded(Update, Vec<u8>),
}
#[derive(Default)]
pub struct Updater {
    rx: Option<Receiver<Result<Response>>>,
    offer: Option<Update>,
    ready: Option<Vec<u8>>,
    message: String,
}
impl Updater {
    fn run(&mut self, f: impl FnOnce() -> Result<Response> + Send + 'static) {
        let (tx, rx) = mpsc::channel();
        self.rx = Some(rx);
        std::thread::spawn(move || {
            let _ = tx.send(f());
        });
    }
    pub fn check(&mut self) {
        self.message = "Checking GitHub…".into();
        self.run(|| Ok(Response::Checked(select(&fetch(API, 2 << 20)?, VERSION)?)));
    }
    pub fn ui(&mut self, ui: &mut egui::Ui, blocked: bool) -> bool {
        if let Some(Ok(response)) = self.rx.as_ref().map(|r| r.try_recv()) {
            self.rx = None;
            match response {
                Ok(Response::Checked(Some(u))) => {
                    self.message = format!("{} available", u.tag);
                    self.offer = Some(u);
                }
                Ok(Response::Checked(None)) => self.message = "Up to date".into(),
                Ok(Response::Downloaded(u, bytes)) => {
                    self.offer = Some(u);
                    self.ready = Some(bytes);
                    self.message = "Size and SHA-256 verified".into();
                }
                Err(e) => self.message = e.to_string(),
            }
        }
        let mut quit = false;
        ui.menu_button(
            if self.offer.is_some() {
                "Update available"
            } else {
                "Help"
            },
            |ui| {
                ui.label(format!("Voxamatic {VERSION}"));
                ui.label(&self.message);
                if self.offer.is_none()
                    && self.rx.is_none()
                    && ui.button("Check for updates").clicked()
                {
                    self.check();
                }
                if let Some(update) = &self.offer {
                    ui.label(format!(
                        "{} · {:.1} MiB",
                        update.tag,
                        update.size as f32 / 1048576.
                    ));
                    let supported = cfg!(target_arch = "x86_64")
                        && (cfg!(windows)
                            || (cfg!(target_os = "linux")
                                && std::env::var_os("APPIMAGE").is_some()));
                    if supported {
                        if blocked {
                            ui.label("Stop play and save edits before installation.");
                        }
                        if let Some(bytes) = &self.ready {
                            if ui
                                .add_enabled(!blocked, egui::Button::new("Install and restart"))
                                .clicked()
                            {
                                match install(bytes) {
                                    Ok(()) => quit = true,
                                    Err(e) => self.message = e.to_string(),
                                }
                            }
                        } else if ui.button("Download update").clicked() {
                            let u = self.offer.take().unwrap();
                            self.message = "Downloading…".into();
                            self.run(move || {
                                let data = fetch(
                                    &format!("{RELEASES}/download/{}/{FILE}", u.tag),
                                    u.size,
                                )?;
                                verify(&u, &data)?;
                                Ok(Response::Downloaded(u, data))
                            });
                        }
                    }
                    if ui.button("Dismiss").clicked() {
                        self.offer = None;
                        self.ready = None;
                        self.message.clear();
                    }
                }
                ui.hyperlink_to("View releases", RELEASES);
            },
        );
        quit
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn reject_downgrades_and_modified_downloads() {
        let r=serde_json::json!({"tag_name":"v0.1.12","assets":[{"name":FILE,"size":3,"digest":format!("sha256:{:x}",Sha256::digest(b"abc"))}]}).to_string();
        assert!(select(r.as_bytes(), "0.1.13").unwrap().is_none());
        let u = select(r.as_bytes(), "0.1.9").unwrap().unwrap();
        verify(&u, b"abc").unwrap();
        assert!(verify(&u, b"xyz").is_err());
        assert!(verify(&u, b"ab").is_err());
    }
}

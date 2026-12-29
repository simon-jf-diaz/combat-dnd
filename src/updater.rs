//! Mise à jour automatique depuis les versions publiées sur GitHub.

use eframe::egui;
use sha2::{Digest, Sha256};
use std::{
    fs,
    path::{Path, PathBuf},
    process::Command,
    sync::mpsc::{Receiver, Sender, channel},
    thread,
    time::Duration,
};

pub const DOWNLOAD_PAGE: &str = "https://github.com/simon-jf-diaz/combat-dnd/releases/latest";
const FILES_URL: &str = "https://github.com/simon-jf-diaz/combat-dnd/releases/latest/download";
const DEB_PATH: &str = "/usr/bin/combat-dnd";
const MAX_SIZE: u64 = 100 * 1024 * 1024;

type Result<T> = std::result::Result<T, Box<dyn std::error::Error + Send + Sync>>;

pub enum Status {
    /// Rien à signaler : à jour, hors ligne ou vérification en cours.
    Quiet,
    /// Paquet vérifié, en attente du mot de passe administrateur.
    DebReady {
        version: String,
        deb: PathBuf,
    },
    Installing,
    /// Sera utilisée au prochain démarrage.
    Installed {
        version: String,
    },
    Failed(String),
}

pub struct Updater {
    pub status: Status,
    /// Relevé au démarrage : le chemin n'est plus fiable après remplacement.
    exe: Option<PathBuf>,
    sender: Sender<Status>,
    receiver: Receiver<Status>,
}

impl Updater {
    pub fn new() -> Self {
        let (sender, receiver) = channel();
        Updater {
            status: Status::Quiet,
            exe: std::env::current_exe().ok(),
            sender,
            receiver,
        }
    }

    /// Lance la vérification. Seules les versions publiées se mettent à jour,
    /// pour ne pas écraser une version compilée soi-même.
    pub fn start(&self, ctx: &egui::Context) {
        let Some(exe) = self.exe.clone() else { return };
        if option_env!("COMBAT_OFFICIAL").is_some() {
            self.spawn(ctx, move || {
                update(FILES_URL, env!("CARGO_PKG_VERSION"), &exe)
            });
        }
    }

    pub fn install_deb(&mut self, ctx: &egui::Context) {
        let Status::DebReady { version, deb } =
            std::mem::replace(&mut self.status, Status::Installing)
        else {
            return;
        };
        self.spawn(ctx, move || {
            let status = Command::new("pkexec")
                .args(["apt-get", "install", "-y"])
                .arg(&deb)
                .status();
            match status {
                Ok(s) if s.success() => {
                    let _ = fs::remove_file(&deb);
                    Status::Installed { version }
                }
                _ => Status::Failed("Mise à jour non installée.".into()),
            }
        });
    }

    fn spawn(&self, ctx: &egui::Context, work: impl FnOnce() -> Status + Send + 'static) {
        let (sender, ctx) = (self.sender.clone(), ctx.clone());
        thread::spawn(move || {
            let _ = sender.send(work());
            ctx.request_repaint();
        });
    }

    pub fn poll(&mut self) {
        if let Ok(status) = self.receiver.try_recv() {
            self.status = status;
        }
    }

    /// Démarre la nouvelle version ; l'appelant ferme ensuite celle-ci.
    pub fn launch_new(&self) -> std::io::Result<()> {
        let exe = self.exe.as_ref().ok_or(std::io::ErrorKind::NotFound)?;
        Command::new(exe)
            .args(std::env::args_os().skip(1))
            .spawn()?;
        Ok(())
    }
}

fn update(url: &str, current: &str, exe: &Path) -> Status {
    let is_deb = exe == Path::new(DEB_PATH);
    let suffix = if is_deb {
        "-linux-amd64.deb"
    } else if cfg!(all(windows, target_arch = "x86_64")) {
        "-windows-portable.exe"
    } else if cfg!(all(target_os = "linux", target_arch = "x86_64")) {
        "-linux-portable.tar.gz"
    } else {
        return Status::Quiet;
    };
    // Hors ligne ou GitHub indisponible : on réessaiera au prochain lancement.
    let Ok(sums) = download(&format!("{url}/SHA256SUMS")) else {
        return Status::Quiet;
    };
    let Some(release) = find_release(&String::from_utf8_lossy(&sums), suffix) else {
        return Status::Quiet;
    };
    if parse_version(&release.version) <= parse_version(current) {
        return Status::Quiet;
    }
    let version = release.version.clone();
    let result = fetch(url, &release).and_then(|file| {
        if is_deb {
            return Ok(Status::DebReady {
                version: version.clone(),
                deb: file,
            });
        }
        replace_exe(&file)?;
        Ok(Status::Installed {
            version: version.clone(),
        })
    });
    result.unwrap_or_else(|e| Status::Failed(format!("Mise à jour {version} impossible : {e}")))
}

#[derive(Debug, PartialEq)]
struct Release {
    version: String,
    file: String,
    sha256: String,
}

/// Cherche notre fichier dans SHA256SUMS (`<empreinte>  combat-dnd-<version><suffixe>`).
fn find_release(sums: &str, suffix: &str) -> Option<Release> {
    sums.lines().find_map(|line| {
        let (sha256, file) = line.split_once(' ')?;
        let file = file.trim_start_matches([' ', '*']).trim_end();
        let version = file.strip_prefix("combat-dnd-")?.strip_suffix(suffix)?;
        // Garantit aussi que le nom ne contient aucun chemin.
        parse_version(version)?;
        Some(Release {
            version: version.into(),
            file: file.into(),
            sha256: sha256.to_lowercase(),
        })
    })
}

fn parse_version(text: &str) -> Option<[u32; 3]> {
    let parts: Vec<u32> = text
        .split('.')
        .map(|p| p.parse().ok())
        .collect::<Option<_>>()?;
    parts.try_into().ok()
}

fn download(url: &str) -> Result<Vec<u8>> {
    let agent: ureq::Agent = ureq::Agent::config_builder()
        .timeout_connect(Some(Duration::from_secs(15)))
        .timeout_global(Some(Duration::from_secs(600)))
        .build()
        .into();
    let mut response = agent.get(url).call()?;
    Ok(response
        .body_mut()
        .with_config()
        .limit(MAX_SIZE)
        .read_to_vec()?)
}

fn sha256(bytes: &[u8]) -> String {
    Sha256::digest(bytes)
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect()
}

/// Télécharge et vérifie le fichier, sauf s'il l'a déjà été.
fn fetch(url: &str, release: &Release) -> Result<PathBuf> {
    let dir = dirs::cache_dir()
        .ok_or("dossier de cache introuvable")?
        .join("combat-dnd");
    let path = dir.join(&release.file);
    if fs::read(&path).is_ok_and(|bytes| sha256(&bytes) == release.sha256) {
        return Ok(path);
    }
    let bytes = download(&format!("{url}/{}", release.file))?;
    if sha256(&bytes) != release.sha256 {
        return Err("fichier téléchargé corrompu".into());
    }
    fs::create_dir_all(&dir)?;
    fs::write(&path, bytes)?;
    Ok(path)
}

/// Remplace l'exécutable en cours par celui du fichier portable.
fn replace_exe(file: &Path) -> Result<()> {
    if file.extension().is_some_and(|e| e == "gz") {
        let mut archive = tar::Archive::new(flate2::read::GzDecoder::new(fs::File::open(file)?));
        let new = file.with_file_name("combat-dnd.new");
        let mut found = false;
        for entry in archive.entries()? {
            let mut entry = entry?;
            if entry.path()? == Path::new("combat-dnd/combat-dnd") {
                std::io::copy(&mut entry, &mut fs::File::create(&new)?)?;
                found = true;
                break;
            }
        }
        if !found {
            return Err("archive inattendue".into());
        }
        self_replace::self_replace(&new)?;
        let _ = fs::remove_file(new);
    } else {
        self_replace::self_replace(file)?;
    }
    let _ = fs::remove_file(file);
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn versions_compare_numerically() {
        assert!(parse_version("0.10.0") > parse_version("0.9.9"));
        for bad in ["", "1.2", "1.2.3.4", "../1", "1.2.x"] {
            assert_eq!(parse_version(bad), None, "{bad}");
        }
    }

    #[test]
    fn finds_only_our_file() {
        let sums = "aa  combat-dnd-1.2.3-linux-amd64.deb\n\
                    BB *combat-dnd-1.2.3-windows-portable.exe\r\n\
                    cc  combat-dnd-../../x-linux-portable.tar.gz\n";
        let release = find_release(sums, "-windows-portable.exe").unwrap();
        assert_eq!(
            (release.version.as_str(), release.sha256.as_str()),
            ("1.2.3", "bb")
        );
        assert_eq!(find_release(sums, "-linux-portable.tar.gz"), None);
        assert_eq!(find_release("Not Found", "-linux-amd64.deb"), None);
    }

    /// Test complet, lancé par `packaging/test-maj.sh` avec un serveur local :
    /// une copie du programme de test se remplace elle-même.
    #[test]
    #[ignore = "demande un serveur local"]
    fn replaces_running_program() {
        let url = std::env::var("COMBAT_TEST_URL").unwrap();
        let exe = std::env::current_exe().unwrap();
        if std::env::var_os("COMBAT_TEST_CHILD").is_some() {
            // Déjà à jour : ne touche à rien.
            assert!(matches!(update(&url, "999.0.0", &exe), Status::Quiet));
            match update(&url, "0.0.1", &exe) {
                Status::Installed { .. } => return,
                Status::Failed(e) => panic!("{e}"),
                _ => panic!("aucune mise à jour trouvée"),
            }
        }
        let dir = std::env::temp_dir().join(format!("combat-dnd-maj-{}", std::process::id()));
        fs::create_dir_all(&dir).unwrap();
        let copy = dir.join(exe.file_name().unwrap());
        fs::copy(&exe, &copy).unwrap();
        let output = Command::new(&copy)
            .args([
                "--ignored",
                "--exact",
                "updater::tests::replaces_running_program",
            ])
            .env("COMBAT_TEST_CHILD", "1")
            .output()
            .unwrap();
        assert!(output.status.success(), "{output:?}");
        let expected = fs::read(std::env::var("COMBAT_TEST_EXPECTED").unwrap()).unwrap();
        assert!(
            fs::read(&copy).unwrap() == expected,
            "programme non remplacé"
        );
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            assert_eq!(
                fs::metadata(&copy).unwrap().permissions().mode() & 0o111,
                0o111
            );
        }
        // Un fichier altéré doit être refusé.
        let bad = Release {
            version: "9.9.9".into(),
            file: "SHA256SUMS".into(),
            sha256: "00".into(),
        };
        assert!(fetch(&url, &bad).is_err());
        let _ = fs::remove_dir_all(dir);
    }
}

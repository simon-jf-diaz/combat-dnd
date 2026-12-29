//! Sauvegarde automatique du combat en JSON.

use crate::model::Combat;
use std::{
    fs, io,
    path::{Path, PathBuf},
};

pub fn default_path() -> PathBuf {
    dirs::data_dir()
        .unwrap_or_else(|| PathBuf::from("."))
        .join("combat-dnd")
        .join("combat.json")
}

/// Charge le combat. Un fichier illisible est mis de côté plutôt qu'écrasé.
pub fn load(path: &Path) -> (Combat, String) {
    let result = match fs::read_to_string(path) {
        Err(e) if e.kind() == io::ErrorKind::NotFound => return Default::default(),
        Err(e) => Err(e.to_string()),
        Ok(text) => serde_json::from_str(&text).map_err(|e| e.to_string()),
    };
    match result {
        Ok(combat) => (combat, String::new()),
        Err(error) => {
            let backup = path.with_extension("json.illisible");
            let _ = fs::rename(path, &backup);
            let message = format!(
                "Sauvegarde illisible ({error}), mise de côté dans {}",
                backup.display()
            );
            (Combat::default(), message)
        }
    }
}

/// Écrit dans un fichier temporaire puis renomme, pour ne jamais laisser
/// une sauvegarde à moitié écrite.
pub fn save(path: &Path, combat: &Combat) -> io::Result<()> {
    if let Some(dir) = path.parent() {
        fs::create_dir_all(dir)?;
    }
    let temporary = path.with_extension("json.tmp");
    fs::write(&temporary, serde_json::to_string_pretty(combat)?)?;
    fs::rename(temporary, path)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::{Dice, Kind, NewCombatant};

    #[test]
    fn round_trip_and_corrupt_file() {
        let dir = std::env::temp_dir().join(format!("combat-dnd-test-{}", std::process::id()));
        let path = dir.join("combat.json");
        assert_eq!(load(&path).0, Combat::default());

        let mut combat = Combat::default();
        combat.add(NewCombatant {
            name: "Élia".into(),
            kind: Kind::Player,
            initiative: Some(12),
            init_mod: 1,
            hp: Dice::parse("20").unwrap(),
            ac: 14,
            count: 1,
        });
        save(&path, &combat).unwrap();
        assert_eq!(load(&path).0, combat);

        fs::write(&path, "{oups").unwrap();
        let (loaded, message) = load(&path);
        assert_eq!(loaded, Combat::default());
        assert!(message.contains("illisible"));
        assert!(dir.join("combat.json.illisible").exists());
        fs::remove_dir_all(dir).unwrap();
    }
}

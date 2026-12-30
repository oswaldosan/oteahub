//! Paso de tonycode a OteaHub.
//!
//! El actualizador de tonycode instala y abre `tonycode.app`. Por eso CI publica también un
//! `tonycode.app` puente: lleva dentro OteaHub.app, la instala y la abre. Mientras queden sesiones
//! abiertas de antes, el puente sigue atendiendo sus hooks (`tonycode hook`) y su `./tc`.

use std::path::{Path, PathBuf};

fn exe() -> PathBuf {
    std::env::current_exe().unwrap_or_default()
}

/// OteaHub.app incluida dentro del puente, según la ruta del ejecutable.
fn payload(exe: &Path) -> Option<PathBuf> {
    let p = exe.parent()?.parent()?.join("Resources").join("OteaHub.app");
    (exe.file_name()? == "tonycode" && p.is_dir()).then_some(p)
}

pub fn is_bridge() -> bool {
    payload(&exe()).is_some()
}

/// Instala OteaHub.app (si no está ya) y la abre.
pub fn run() -> i32 {
    let Some(src) = payload(&exe()) else { return 1 };
    let apps = crate::config::home().join("Applications");
    let dst = apps.join("OteaHub.app");
    if !dst.exists() {
        let tmp = apps.join(".OteaHub.app.nueva");
        let _ = std::fs::create_dir_all(&apps);
        let _ = std::fs::remove_dir_all(&tmp);
        let copied = std::process::Command::new("ditto").arg(&src).arg(&tmp).status().map(|s| s.success()).unwrap_or(false);
        if !copied || std::fs::rename(&tmp, &dst).is_err() {
            crate::log::log("no pude instalar OteaHub.app; la abro desde el puente");
            return open(&src);
        }
        crate::log::log("OteaHub.app instalada desde tonycode");
    }
    open(&dst)
}

fn open(app: &Path) -> i32 {
    if crate::config::env_var("NO_OPEN").is_some() {
        return 0;
    }
    std::process::Command::new("open").arg(app).status().map(|s| i32::from(!s.success())).unwrap_or(1)
}

/// Quita el puente cuando ya nadie lo usa: solo si es el puente (nunca otra app) y no quedan sesiones de antes.
pub fn cleanup() {
    if !cfg!(target_os = "macos") || crate::daemon::legacy() || !exe().ends_with("OteaHub.app/Contents/MacOS/oteahub") {
        return;
    }
    let app = crate::config::home().join("Applications").join("tonycode.app");
    if payload(&app.join("Contents/MacOS/tonycode")).is_some() {
        match std::fs::remove_dir_all(&app) {
            Ok(()) => crate::log::log("puente tonycode.app eliminado"),
            Err(e) => crate::log::log(format!("no pude quitar el puente tonycode.app: {e}")),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn detects_only_the_bridge() {
        let d = std::env::temp_dir().join("oh-bridge");
        let _ = std::fs::remove_dir_all(&d);
        let c = d.join("tonycode.app/Contents");
        std::fs::create_dir_all(c.join("Resources")).unwrap();
        assert!(payload(&c.join("MacOS/tonycode")).is_none());
        std::fs::create_dir_all(c.join("Resources/OteaHub.app")).unwrap();
        assert!(payload(&c.join("MacOS/tonycode")).is_some());
        assert!(payload(&c.join("MacOS/oteahub")).is_none());
    }
}

//! Revisa si hay una versión nueva de OteaHub y permite actualizar con un clic.
//!
//! Dos canales: quien instaló desde el código sigue los commits de su clon; quien descargó la
//! app sigue los releases publicados en GitHub.

use crate::trf;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::{Arc, Mutex};
use std::time::Duration;

pub const BUILT_COMMIT: &str = env!("OTEAHUB_COMMIT");

#[derive(Clone, Default)]
pub enum Upd {
    #[default]
    Unknown,
    NoRepo,
    UpToDate,
    Available(Vec<String>),
    Error(String),
}

/// Carpeta del código fuente: la que anotó install.sh, o donde se compiló.
pub fn source_dir() -> PathBuf {
    if let Ok(s) = std::fs::read_to_string(crate::config::app_dir().join("source_dir")) {
        let p = PathBuf::from(s.trim());
        if p.join(".git").exists() {
            return p;
        }
    }
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
}

/// Repo de GitHub donde CI publica los builds.
pub const REPO: &str = "oswaldosan/oteahub";

pub fn short_commit() -> String {
    BUILT_COMMIT.chars().take(7).collect()
}

fn git(dir: &Path, args: &[&str]) -> Result<String, String> {
    let o = Command::new("git").args(args).current_dir(dir).output().map_err(|e| e.to_string())?;
    if o.status.success() {
        Ok(String::from_utf8_lossy(&o.stdout).trim().to_string())
    } else {
        Err(String::from_utf8_lossy(&o.stderr).trim().to_string())
    }
}

/// El .app desde el que corre el programa.
fn bundle() -> Option<PathBuf> {
    let exe = std::env::current_exe().ok()?;
    exe.ancestors().find(|p| p.extension().is_some_and(|e| e == "app")).map(Path::to_path_buf)
}

/// La app descargada de un release: no hay clon, o corre fuera de donde instala install.sh.
fn downloaded() -> Option<PathBuf> {
    let app = bundle()?;
    let built_here = app == crate::config::home().join("Applications/OteaHub.app") && source_dir().join(".git").exists();
    (!built_here).then_some(app)
}

fn version(s: &str) -> Option<[u32; 3]> {
    let mut n = s.trim().trim_start_matches('v').split('.').map(|x| x.parse().ok());
    let v = [n.next()??, n.next()??, n.next()??];
    n.next().is_none().then_some(v)
}

/// Versión del último release según la redirección de `releases/latest` (sin usar la API, que tiene límite).
fn latest_tag(url: &str) -> Option<&str> {
    url.trim().rsplit_once("/releases/tag/").map(|(_, t)| t)
}

fn check_release() -> Upd {
    let url = format!("https://github.com/{REPO}/releases/latest");
    let out = Command::new("curl").args(["-sSI", "--max-time", "20", "-o", "/dev/null", "-w", "%{redirect_url}", &url]).output();
    let o = match out {
        Ok(o) if o.status.success() => String::from_utf8_lossy(&o.stdout).into_owned(),
        Ok(o) => return Upd::Error(String::from_utf8_lossy(&o.stderr).trim().to_string()),
        Err(e) => return Upd::Error(e.to_string()),
    };
    match latest_tag(&o) {
        Some(tag) if version(tag) > version(env!("CARGO_PKG_VERSION")) => Upd::Available(vec![format!("OTEA HUB {tag}")]),
        _ => Upd::UpToDate,
    }
}

/// Hay actualización si el remoto tiene commits (o un release) que este binario no incluye.
pub fn check() -> Upd {
    if downloaded().is_some() {
        return check_release();
    }
    let dir = source_dir();
    if !dir.join(".git").exists() {
        return Upd::NoRepo;
    }
    if git(&dir, &["rev-parse", "--abbrev-ref", "@{u}"]).is_err() {
        return Upd::NoRepo;
    }
    if let Err(e) = git(&dir, &["fetch", "--quiet"]) {
        return Upd::Error(trf!("git fetch falló: {e}", "git fetch failed: {e}"));
    }
    let base = if BUILT_COMMIT.is_empty() { "HEAD".to_string() } else { BUILT_COMMIT.to_string() };
    match git(&dir, &["log", "--oneline", "--no-decorate", &format!("{base}..@{{u}}")]) {
        Ok(out) if out.is_empty() => Upd::UpToDate,
        Ok(out) => Upd::Available(out.lines().map(|l| l.to_string()).collect()),
        Err(e) => Upd::Error(e),
    }
}

/// Hilo que revisa al iniciar y cada 30 minutos.
pub fn spawn_checker(state: Arc<Mutex<Upd>>, ctx: egui::Context) {
    std::thread::spawn(move || loop {
        let r = check();
        if let Ok(mut s) = state.lock() {
            *s = r;
        }
        ctx.request_repaint();
        std::thread::sleep(Duration::from_secs(30 * 60));
    });
}

/// Script de actualización: pull, y luego baja el build precompilado de CI (segundos).
/// Si ese build aún no existe (o no es Apple Silicon), compila con install.sh.
pub fn update_script(dir: &Path) -> String {
    format!(
        r#"set -e
cd '{dir}'
git pull --ff-only
SHA=$(git rev-parse --short=7 HEAD)
ZIP="oteahub-macos-arm64.zip"
TMP=$(mktemp -d)
OK=0
if [ "$(uname -m)" = "arm64" ] && [ "$(uname)" = "Darwin" ]; then
  echo "==> Buscando build precompilado b-$SHA"
  if curl -fsSL -o "$TMP/$ZIP" "https://github.com/{repo}/releases/download/b-$SHA/$ZIP" 2>/dev/null; then OK=1;
  elif command -v gh >/dev/null 2>&1 && gh release download "b-$SHA" -R {repo} -p "$ZIP" -D "$TMP" --clobber 2>/dev/null; then OK=1; fi
fi
if [ "$OK" = "1" ]; then
  ditto -x -k "$TMP/$ZIP" "$TMP/x"
  mkdir -p "$HOME/Applications"
  rm -rf "$HOME/Applications/OteaHub.app"
  mv "$TMP/x/OteaHub.app" "$HOME/Applications/OteaHub.app"
  mkdir -p "$HOME/.oteahub" && pwd > "$HOME/.oteahub/source_dir"
  echo "==> Instalado el build precompilado"
else
  echo "==> No hay build precompilado para $SHA todavía; compilando"
  ./install.sh --no-open
fi
rm -rf "$TMP"
echo
echo OTEAHUB_UPDATE_OK
"#,
        dir = dir.display().to_string().replace('\'', "'\\''"),
        repo = REPO
    )
}

/// Actualiza una app descargada: baja el último release, revisa su firma y la cambia en su lugar.
/// Si la app instalada está firmada con un equipo de Apple, exige que la nueva sea del mismo.
pub fn release_script(app: &Path, base: &str) -> String {
    format!(
        r#"set -e
APP='{app}'
DIR=$(dirname "$APP")
case "$APP" in
  /Volumes/*|*/AppTranslocation/*) echo "Mueve OteaHub.app a Aplicaciones y ábrela desde ahí. / Move OteaHub.app to Applications and open it from there."; exit 1;;
esac
if [ ! -w "$DIR" ]; then echo "Sin permiso para escribir en $DIR / No permission to write to $DIR"; exit 1; fi
NEW="$DIR/.OteaHub.new"
OLD="$DIR/.OteaHub.old"
rm -rf "$NEW" "$OLD"
mkdir "$NEW"
trap 'rm -rf "$NEW"' EXIT
echo "==> {base}/OteaHub-macos.zip"
curl -fL --progress-bar -o "$NEW/app.zip" '{base}/OteaHub-macos.zip'
ditto -x -k "$NEW/app.zip" "$NEW"
codesign --verify --deep --strict "$NEW/OteaHub.app"
team() {{ codesign -dv "$1" 2>&1 | sed -n 's/^TeamIdentifier=//p' | grep -v '^not set$' || true; }}
T=$(team "$APP")
if [ -n "$T" ] && [ "$T" != "$(team "$NEW/OteaHub.app")" ]; then echo "La firma no coincide / Signature mismatch"; exit 1; fi
mv "$APP" "$OLD"
if ! mv "$NEW/OteaHub.app" "$APP"; then mv "$OLD" "$APP"; exit 1; fi
rm -rf "$OLD"
echo
echo OTEAHUB_UPDATE_OK
"#,
        app = app.display().to_string().replace('\'', "'\\''"),
    )
}

/// Comando que actualiza y carpeta donde corre. Imprime una marca al terminar bien.
pub fn update_command() -> (String, Vec<String>, PathBuf) {
    if let Some(app) = downloaded() {
        let s = release_script(&app, &format!("https://github.com/{REPO}/releases/latest/download"));
        return ("/bin/bash".into(), vec!["-c".into(), s], crate::config::home());
    }
    let sh = std::env::var("SHELL").unwrap_or_else(|_| "/bin/zsh".into());
    let dir = source_dir();
    (sh, vec!["-lc".into(), update_script(&dir)], dir)
}

/// Relanza la app instalada y sale.
pub fn relaunch() {
    #[cfg(target_os = "macos")]
    {
        let app = downloaded().unwrap_or_else(|| crate::config::home().join("Applications/OteaHub.app"));
        let _ = Command::new("sh").args(["-c", "sleep 1; open \"$0\""]).arg(app).spawn();
    }
    #[cfg(not(target_os = "macos"))]
    {
        if let Ok(exe) = std::env::current_exe() {
            let _ = Command::new("sh").args(["-c", &format!("sleep 1; '{}' &", exe.display())]).spawn();
        }
    }
    std::process::exit(0);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn compares_releases() {
        let url = "https://github.com/oswaldosan/oteahub/releases/tag/v0.10.0";
        assert_eq!(latest_tag(url), Some("v0.10.0"));
        assert_eq!(latest_tag("https://github.com/oswaldosan/oteahub/releases"), None);
        assert!(version("v0.10.0") > version("0.9.9"));
        assert!(version("0.2.0") == version("v0.2.0"));
        // Un tag que no es una versión nunca cuenta como nuevo.
        assert_eq!(version("b-506bf56"), None);
        assert!(version("b-506bf56") < version("0.1.0"));
    }

    #[test]
    fn release_script_is_valid_shell() {
        let s = release_script(Path::new("/tmp/it's here/OteaHub.app"), "https://x");
        let ok = Command::new("bash").args(["-n", "-c", &s]).status().unwrap().success();
        assert!(ok, "script inválido:\n{s}");
    }

    /// Actualiza de verdad una app de mentira, y no la toca si la descarga viene dañada.
    #[cfg(target_os = "macos")]
    #[test]
    fn replaces_the_app_in_place() {
        let d = std::env::temp_dir().join("oh-release");
        let _ = std::fs::remove_dir_all(&d);
        let run = |c: &str| Command::new("bash").args(["-c", c]).current_dir(&d).status().unwrap().success();
        std::fs::create_dir_all(d.join("web")).unwrap();
        let make = |to: &str, bin: &str| {
            assert!(run(&format!(
                "mkdir -p {to}/OteaHub.app/Contents/MacOS && cp {bin} {to}/OteaHub.app/Contents/MacOS/oteahub && \
                 printf '<plist version=\"1.0\"><dict><key>CFBundleExecutable</key><string>oteahub</string><key>CFBundleIdentifier</key><string>t</string></dict></plist>' > {to}/OteaHub.app/Contents/Info.plist && \
                 codesign --force --deep -s - {to}/OteaHub.app"
            )));
        };
        make("Apps", "/bin/ls");
        make("web", "/bin/cat");
        assert!(run("cd web && ditto -c -k --keepParent OteaHub.app OteaHub-macos.zip"));
        let app = d.join("Apps/OteaHub.app");
        let s = release_script(&app, &format!("file://{}/web", d.display()));

        assert!(run(&s));
        assert!(run("cmp web/OteaHub.app/Contents/MacOS/oteahub Apps/OteaHub.app/Contents/MacOS/oteahub"));
        assert!(run("test \"$(ls -A Apps)\" = OteaHub.app"));

        std::fs::write(d.join("web/OteaHub-macos.zip"), "roto").unwrap();
        assert!(!run(&s));
        assert!(run("codesign --verify Apps/OteaHub.app"));
    }
}

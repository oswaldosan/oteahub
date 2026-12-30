use std::path::Path;
use std::process::Command;

pub fn run(cwd: &Path, args: &[&str]) -> Result<String, String> {
    let o = Command::new("git")
        .args(args)
        .current_dir(cwd)
        .output()
        .map_err(|e| format!("no se pudo ejecutar git: {e}"))?;
    if o.status.success() {
        Ok(String::from_utf8_lossy(&o.stdout).to_string())
    } else {
        Err(String::from_utf8_lossy(&o.stderr).trim().to_string())
    }
}

pub fn branch(cwd: &Path) -> String {
    // Lee .git/HEAD directamente: se consulta cada pocos segundos y lanzar git trababa la interfaz.
    for dir in cwd.ancestors() {
        let dot = dir.join(".git");
        let Ok(meta) = std::fs::metadata(&dot) else { continue };
        let git_dir = if meta.is_dir() {
            dot
        } else {
            // Worktree: .git es un archivo "gitdir: <ruta>".
            let Ok(s) = std::fs::read_to_string(&dot) else { return String::new() };
            let Some(p) = s.trim().strip_prefix("gitdir:") else { return String::new() };
            dir.join(p.trim())
        };
        let head = std::fs::read_to_string(git_dir.join("HEAD")).unwrap_or_default();
        return match head.trim().strip_prefix("ref: refs/heads/") {
            Some(b) => b.to_string(),
            None if head.is_empty() => String::new(),
            None => "HEAD".into(),
        };
    }
    String::new()
}

pub fn is_repo(cwd: &Path) -> bool {
    run(cwd, &["rev-parse", "--is-inside-work-tree"]).is_ok()
}

/// Corre un comando en el shell de login del usuario (para tener `gh`, llaves, PATH de Homebrew).
pub fn sh(cwd: &Path, cmd: &str) -> Result<String, String> {
    let shell = std::env::var("SHELL").unwrap_or_else(|_| "/bin/zsh".into());
    let o = Command::new(shell)
        .args(["-lc", cmd])
        .current_dir(cwd)
        .output()
        .map_err(|e| e.to_string())?;
    let out = String::from_utf8_lossy(&o.stdout).to_string();
    if o.status.success() {
        Ok(out)
    } else {
        let err = String::from_utf8_lossy(&o.stderr).trim().to_string();
        Err(if err.is_empty() { out.trim().to_string() } else { err })
    }
}

/// Comillas simples seguras para el shell.
pub fn q(s: &str) -> String {
    format!("'{}'", s.replace('\'', "'\\''"))
}

#[derive(Clone, Debug, PartialEq)]
pub struct Pr {
    pub state: String,
    pub url: String,
}

/// Lee la salida JSON de `gh pr view --json state,url`.
pub fn parse_pr(json: &str) -> Option<Pr> {
    let v: serde_json::Value = serde_json::from_str(json).ok()?;
    Some(Pr { state: v["state"].as_str()?.to_string(), url: v["url"].as_str()?.to_string() })
}

/// Estado del PR de una rama, si existe.
pub fn pr_status(cwd: &Path, branch: &str) -> Option<Pr> {
    sh(cwd, &format!("gh pr view {} --json state,url", q(branch))).ok().and_then(|s| parse_pr(&s))
}

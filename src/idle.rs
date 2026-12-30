//! Cierre de terminales inactivas: decide, mirando los procesos, cuáles se pueden cerrar sin
//! interrumpir nada (un servidor de desarrollo, un comando en segundo plano, un sub agente).

use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::Duration;

pub struct Candidate {
    pub key: String,
    pub shell: bool,
    /// Solo si la PTY es local; con daemon se le pregunta a él.
    pub pid: Option<u32>,
    pub transcript: Option<PathBuf>,
}

#[derive(Default)]
pub struct Check {
    running: bool,
    /// (claves que se pueden cerrar, la pidió el usuario)
    pub done: Option<(HashSet<String>, bool)>,
}

pub struct Proc {
    pub pid: u32,
    pub ppid: u32,
    pub cmd: String,
}

/// Salida de `ps -axo pid=,ppid=,command=`.
pub fn parse_ps(s: &str) -> Vec<Proc> {
    s.lines()
        .filter_map(|l| {
            let (pid, rest) = l.trim_start().split_once(char::is_whitespace)?;
            let (ppid, cmd) = rest.trim_start().split_once(char::is_whitespace)?;
            Some(Proc { pid: pid.parse().ok()?, ppid: ppid.parse().ok()?, cmd: cmd.trim().to_string() })
        })
        .collect()
}

fn descendants(procs: &[Proc], root: u32) -> Vec<&Proc> {
    let mut out: Vec<&Proc> = Vec::new();
    let mut seen = HashSet::from([root]);
    let mut stack = vec![root];
    while let Some(p) = stack.pop() {
        for c in procs.iter().filter(|c| c.ppid == p) {
            if seen.insert(c.pid) {
                stack.push(c.pid);
                out.push(c);
            }
        }
    }
    out
}

/// ¿Hay algo corriendo que se perdería? En un shell, cualquier proceso hijo. En Claude, los
/// comandos de su herramienta Bash (los lanza con un "shell-snapshot"); sus servidores MCP no cuentan.
pub fn busy(procs: &[Proc], root: u32, shell: bool) -> bool {
    let d = descendants(procs, root);
    if shell { !d.is_empty() } else { d.iter().any(|p| p.cmd.contains("shell-snapshots")) }
}

/// Los sub agentes escriben en `<sesión>/`, junto al historial: si cambió hace poco, siguen trabajando.
fn agents_writing(transcript: &Path) -> bool {
    fn recent(dir: &Path, depth: u8) -> bool {
        let Ok(rd) = std::fs::read_dir(dir) else { return false };
        rd.flatten().any(|e| match e.metadata() {
            Ok(m) if m.is_dir() => depth > 0 && recent(&e.path(), depth - 1),
            Ok(m) => m.modified().ok().and_then(|t| t.elapsed().ok()).map(|d| d < Duration::from_secs(180)).unwrap_or(false),
            Err(_) => false,
        })
    }
    recent(&transcript.with_extension(""), 2)
}

fn free(list: &[Candidate], procs: &[Proc], pids: Option<&HashMap<String, u32>>) -> HashSet<String> {
    // Daemon de una versión anterior: no dice qué pid es de quién. Si alguna sesión corre algo, no se toca ninguna.
    let old_busy = || procs.iter().filter(|p| ["tonycode daemon", "oteahub daemon"].iter().any(|n| p.cmd.ends_with(n))).any(|p| busy(procs, p.pid, false));
    list.iter()
        .filter(|c| {
            let idle = match c.pid.or_else(|| pids.and_then(|m| m.get(&c.key).copied())) {
                Some(pid) => !busy(procs, pid, c.shell),
                None => pids.is_none() && !c.shell && !old_busy(),
            };
            idle && !c.transcript.as_deref().map(agents_writing).unwrap_or(false)
        })
        .map(|c| c.key.clone())
        .collect()
}

pub fn spawn_check(check: Arc<Mutex<Check>>, list: Vec<Candidate>, forced: bool, ctx: egui::Context) {
    if let Ok(mut c) = check.lock() {
        if c.running {
            return;
        }
        c.running = true;
    }
    std::thread::spawn(move || {
        let out = std::process::Command::new("ps").args(["-axww", "-o", "pid=,ppid=,command="]).output();
        // Sin la lista de procesos no se cierra nada.
        let keys = match out {
            Ok(o) if o.status.success() => {
                let procs = parse_ps(&String::from_utf8_lossy(&o.stdout));
                free(&list, &procs, crate::daemon::pids().as_ref())
            }
            _ => HashSet::new(),
        };
        if let Ok(mut c) = check.lock() {
            c.running = false;
            c.done = Some((keys, forced));
        }
        ctx.request_repaint();
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    const PS: &str = "  100     1 /Applications/oteahub daemon
  200   100 claude
  201   200 node /x/mcp-server.js
  300   100 claude
  301   300 /bin/zsh -c source /u/.claude-work/shell-snapshots/snapshot-zsh-1.sh && npm run dev
  302   301 node vite
  400   100 -zsh
  500   100 -zsh
  501   500 npm run dev
";

    fn cand(key: &str, shell: bool) -> Candidate {
        Candidate { key: key.into(), shell, pid: None, transcript: None }
    }

    #[test]
    fn keeps_what_is_working() {
        let procs = parse_ps(PS);
        assert_eq!(procs.len(), 9);
        let pids = HashMap::from([("mcp".into(), 200), ("server".into(), 300), ("sh".into(), 400), ("shdev".into(), 500)]);
        let list = [cand("mcp", false), cand("server", false), cand("sh", true), cand("shdev", true), cand("unknown", false)];
        assert_eq!(free(&list, &procs, Some(&pids)), HashSet::from(["mcp".into(), "sh".into()]));
    }

    #[test]
    fn old_daemon_is_conservative() {
        let list = [cand("mcp", false), cand("sh", true)];
        assert!(free(&list, &parse_ps(PS), None).is_empty());
        let calm: String = PS.lines().filter(|l| !l.contains("shell-snapshots")).map(|l| format!("{l}\n")).collect();
        assert_eq!(free(&list, &parse_ps(&calm), None), HashSet::from(["mcp".into()]));
    }

    #[test]
    fn drafts() {
        use crate::term::draft_after;
        assert!(draft_after(false, b"hola"));
        assert!(!draft_after(true, b"\r"));
        assert!(!draft_after(false, b" "));
        assert!(!draft_after(false, b"\x1b[A"));
        assert!(draft_after(true, b"\x1b[D"));
        assert!(draft_after(false, b"\x1b\r"));
        assert!(!draft_after(true, b"\x03"));
    }

    #[test]
    fn branch_without_git() {
        let d = std::env::temp_dir().join("tc-branch");
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(d.join("r/.git/worktrees/w")).unwrap();
        std::fs::create_dir_all(d.join("r/src")).unwrap();
        std::fs::create_dir_all(d.join("w")).unwrap();
        std::fs::write(d.join("r/.git/HEAD"), "ref: refs/heads/main\n").unwrap();
        std::fs::write(d.join("r/.git/worktrees/w/HEAD"), "ref: refs/heads/oteahub/chat-1\n").unwrap();
        std::fs::write(d.join("w/.git"), format!("gitdir: {}\n", d.join("r/.git/worktrees/w").display())).unwrap();
        assert_eq!(crate::git::branch(&d.join("r/src")), "main");
        assert_eq!(crate::git::branch(&d.join("w")), "oteahub/chat-1");
    }
}

//! The AI of a plan the user already has, through their own Claude Code or Codex. BlitzFlow runs that program the way the
//! user would in a terminal and never sees the account. It is started without tools, so all it can do is turn text into text.
use crate::{llm::{Source, Task, prompt, sane}, tr};
use serde_json::{Value, json};
use std::io::{BufRead, BufReader, Write};
use std::path::{Path, PathBuf};
use std::process::{Child, ChildStdin, Command, ExitStatus, Stdio};
use std::sync::mpsc;
use std::time::{Duration, Instant};

const RULES: &str = "You turn text into text. Follow the message and reply with the result alone.";

/// Where these programs end up. What is started from the desktop often does not get the PATH a terminal has.
fn dirs() -> Vec<PathBuf> {
    let mut v: Vec<PathBuf> = std::env::var_os("PATH").map(|p| std::env::split_paths(&p).collect()).unwrap_or_default();
    let home = std::env::home_dir().unwrap_or_default();
    v.extend([".local/bin", ".claude/local", ".bun/bin", ".volta/bin", ".npm-global/bin", ".asdf/shims", ".local/share/mise/shims", ".local/share/pnpm", "Library/pnpm", "scoop/shims"].map(|d| home.join(d)));
    if cfg!(windows) {
        for (k, d) in [("APPDATA", "npm"), ("LOCALAPPDATA", "Microsoft/WinGet/Links"), ("LOCALAPPDATA", "pnpm")] {
            v.extend(std::env::var_os(k).map(|p| Path::new(&p).join(d)));
        }
    } else {
        v.extend(["/opt/homebrew/bin", "/usr/local/bin"].map(PathBuf::from));
        v.extend(std::fs::read_dir(home.join(".nvm/versions/node")).into_iter().flatten().flatten().map(|d| d.path().join("bin")));
    }
    v
}

fn command(exe: &Path) -> Command {
    let mut c = Command::new(exe);
    if let Ok(p) = std::env::join_paths(dirs()) {
        c.env("PATH", p);
    }
    // with a key or another provider in the environment they would bill that and not the plan
    for k in ["ANTHROPIC_API_KEY", "ANTHROPIC_AUTH_TOKEN", "ANTHROPIC_BASE_URL", "CLAUDE_CODE_USE_BEDROCK", "CLAUDE_CODE_USE_VERTEX", "CLAUDE_CODE_USE_FOUNDRY", "CLAUDE_CODE_EFFORT_LEVEL", "CLAUDECODE", "CLAUDE_CODE_ENTRYPOINT", "OPENAI_API_KEY", "OPENAI_BASE_URL", "CODEX_API_KEY"] {
        c.env_remove(k);
    }
    c.env("CLAUDE_CODE_DISABLE_NONESSENTIAL_TRAFFIC", "1");
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        c.creation_flags(0x0800_0000); // CREATE_NO_WINDOW
    }
    c
}

/// Waits for the program to end, and ends it with everything it started when it takes too long.
fn within(mut c: Child, wait: Duration) -> Option<ExitStatus> {
    let end = Instant::now() + wait;
    loop {
        match c.try_wait() {
            Ok(Some(s)) => return Some(s),
            Ok(None) if Instant::now() < end => std::thread::sleep(Duration::from_millis(40)),
            _ => break,
        }
    }
    #[cfg(windows)]
    command(Path::new("taskkill")).args(["/T", "/F", "/PID", &c.id().to_string()]).stdout(Stdio::null()).stderr(Stdio::null()).status().ok();
    c.kill().ok();
    c.wait().ok();
    None
}

pub fn name(who: Source) -> &'static str {
    if who == Source::Claude { "Claude Code" } else { "Codex" }
}

/// One of the two programs and how to run it.
#[derive(Clone, Debug, PartialEq)]
pub struct Cli {
    pub who: Source,
    pub exe: PathBuf,
    /// Empty: whatever the program itself uses.
    pub model: String,
    /// An empty folder to run in, so it finds nothing of the user's to read.
    pub dir: PathBuf,
}

/// The program is running and waits for its one question. Dropping this ends it.
pub struct Ready {
    cli: Cli,
    child: Option<Child>,
    to: Option<ChildStdin>,
    from: mpsc::Receiver<Value>,
}

impl Cli {
    pub fn find(who: Source, model: &str, dir: PathBuf) -> Result<Cli, String> {
        let file = if who == Source::Claude { "claude" } else { "codex" };
        let all = dirs();
        let ends: &[&str] = if cfg!(windows) { &[".exe", ".cmd"] } else { &[""] };
        let exe = ends.iter().flat_map(|e| all.iter().map(move |d| d.join(format!("{file}{e}")))).find(|p| p.is_file());
        let exe = exe.ok_or_else(|| tr!("{} is not on this computer.", "Máy này chưa cài {}.", name(who)))?;
        let model = match model {
            "" if who == Source::Codex => quick(&models(who)),
            "" => "haiku".into(),
            m => m.into(),
        };
        Ok(Cli { who, exe, model, dir })
    }
    pub fn signed_in(&self) -> bool {
        let mut c = command(&self.exe);
        c.args(if self.who == Source::Claude { ["auth", "status"] } else { ["login", "status"] }).stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null());
        c.spawn().is_ok_and(|c| within(c, Duration::from_secs(20)).is_some_and(|s| s.success()))
    }
    /// Done as soon as somebody starts to speak: starting takes as long as answering.
    pub fn start(&self) -> Result<Ready, String> {
        std::fs::create_dir_all(&self.dir).ok();
        let mut c = command(&self.exe);
        c.current_dir(&self.dir).stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::null());
        if self.who == Source::Claude {
            c.args(["-p", "--model", &self.model, "--system-prompt", RULES, "--tools", "", "--no-session-persistence", "--strict-mcp-config", "--setting-sources", "", "--disable-slash-commands", "--input-format", "stream-json", "--output-format", "stream-json", "--verbose"]);
        } else {
            c.args(["app-server", "--disable", "shell_tool", "-c", "web_search=disabled", "-c", "project_doc_max_bytes=0"]);
        }
        let mut child = c.spawn().map_err(|e| tr!("Could not start {} ({e}).", "Không mở được {} ({e}).", name(self.who)))?;
        let (tx, from) = mpsc::channel();
        if let Some(out) = child.stdout.take() {
            std::thread::spawn(move || {
                for l in BufReader::new(out).lines().map_while(Result::ok) {
                    if let Ok(v) = serde_json::from_str(&l) && tx.send(v).is_err() {
                        break;
                    }
                }
            });
        }
        let mut r = Ready { cli: self.clone(), to: child.stdin.take(), child: Some(child), from };
        if self.who == Source::Codex {
            let mut thread = json!({"cwd": self.dir, "sandbox": "read-only", "approvalPolicy": "never", "ephemeral": true, "baseInstructions": RULES});
            if !self.model.is_empty() {
                thread["model"] = json!(self.model);
            }
            r.send(&[json!({"id": 0, "method": "initialize", "params": {"clientInfo": {"name": "blitzflow", "title": "BlitzFlow", "version": env!("CARGO_PKG_VERSION")}}}), json!({"method": "initialized", "params": {}}), json!({"id": 1, "method": "thread/start", "params": thread})]);
        }
        Ok(r)
    }
    pub fn run(&self, ready: Option<Ready>, task: &Task, text: &str, terms: &[String], wait: Duration) -> Result<String, String> {
        let r = match ready.filter(|r| r.cli == *self) {
            Some(r) => r,
            None => self.start()?,
        };
        let (sys, user) = prompt(task, text, terms);
        let got = r.ask(&format!("{sys}\n{user}"), wait)?;
        sane(task, text, &got).ok_or_else(|| tr("The AI gave no usable answer.", "AI trả lời không dùng được.").into())
    }
}

impl Ready {
    fn send(&mut self, all: &[Value]) {
        if let Some(to) = &mut self.to {
            // when it has already ended, the missing answer tells
            to.write_all(all.iter().map(|v| format!("{v}\n")).collect::<String>().as_bytes()).and_then(|_| to.flush()).ok();
        }
    }
    fn next(&self, end: Instant) -> Result<Value, String> {
        self.from.recv_timeout(end.saturating_duration_since(Instant::now())).map_err(|e| match e {
            mpsc::RecvTimeoutError::Timeout => tr("The AI took too long.", "AI trả lời quá chậm.").into(),
            mpsc::RecvTimeoutError::Disconnected => tr!("{} stopped without an answer. Is it still signed in?", "{} dừng mà không trả lời. Xem lại đã đăng nhập chưa.", name(self.cli.who)),
        })
    }
    fn failed(&self, why: &Value) -> String {
        let why: String = why.as_str().unwrap_or("?").chars().take(160).collect();
        format!("{}: {why}", name(self.cli.who))
    }
    fn ask(mut self, text: &str, wait: Duration) -> Result<String, String> {
        let end = Instant::now() + wait;
        if self.cli.who == Source::Claude {
            self.send(&[json!({"type": "user", "message": {"role": "user", "content": text}})]);
            self.to = None;
            loop {
                let v = self.next(end)?;
                if v["type"] == "result" {
                    return if v["is_error"] == true { Err(self.failed(&v["result"])) } else { Ok(v["result"].as_str().unwrap_or("").into()) };
                }
            }
        }
        let mut said = String::new();
        loop {
            let v = self.next(end)?;
            let p = &v["params"];
            if v["error"].is_object() {
                return Err(self.failed(&v["error"]["message"]));
            }
            if v["id"] == 1 {
                let turn = json!({"threadId": v["result"]["thread"]["id"], "input": [{"type": "text", "text": text}], "effort": "low"});
                self.send(&[json!({"id": 2, "method": "turn/start", "params": turn})]);
            }
            match v["method"].as_str() {
                Some("item/completed") if p["item"]["type"] == "agentMessage" => {
                    said = p["item"]["text"].as_str().unwrap_or("").into();
                    if p["item"]["phase"] == "final_answer" {
                        return Ok(said);
                    }
                }
                Some("error") if p["willRetry"] != true => return Err(self.failed(&p["error"]["message"])),
                Some("turn/completed") if p["turn"]["error"].is_object() => return Err(self.failed(&p["turn"]["error"]["message"])),
                Some("turn/completed") => return Ok(said),
                _ => {}
            }
        }
    }
}

impl Drop for Ready {
    fn drop(&mut self) {
        // both end by themselves once nobody can ask any more
        self.to = None;
        if let Some(c) = self.child.take() {
            std::thread::spawn(move || within(c, Duration::from_secs(2)));
        }
    }
}

/// The models to choose from: (id, name). Codex notes down which ones this account has.
pub fn models(who: Source) -> Vec<(String, String)> {
    if who == Source::Claude {
        return ["Haiku", "Sonnet", "Opus"].map(|m| (m.to_lowercase(), m.to_string())).into();
    }
    let dir = std::env::var_os("CODEX_HOME").map(PathBuf::from).or_else(|| Some(std::env::home_dir()?.join(".codex"))).unwrap_or_default();
    listed(&std::fs::read(dir.join("models_cache.json")).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default())
}
fn listed(v: &Value) -> Vec<(String, String)> {
    v["models"].as_array().into_iter().flatten().filter(|m| m["visibility"] == "list").filter_map(|m| { let id = m["slug"].as_str()?; Some((id.into(), m["display_name"].as_str().unwrap_or(id).into())) }).collect()
}
/// The first of the small ones: cleaning up a sentence needs speed more than cleverness.
fn quick(all: &[(String, String)]) -> String {
    all.iter().map(|m| &m.0).find(|id| ["luna", "mini", "nano"].iter().any(|k| id.contains(k))).cloned().unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn picks_a_small_model_when_there_is_one() {
        let m = |id: &str, v: &str| json!({"slug": id, "display_name": id.to_uppercase(), "visibility": v});
        let l = listed(&json!({"models": [m("gpt-6-astra", "list"), m("x-mini", "hide"), m("gpt-6-luna", "list")]}));
        assert_eq!(l.iter().map(|m| (m.0.as_str(), m.1.as_str())).collect::<Vec<_>>(), [("gpt-6-astra", "GPT-6-ASTRA"), ("gpt-6-luna", "GPT-6-LUNA")]);
        assert_eq!((quick(&l).as_str(), quick(&l[..1]).as_str()), ("gpt-6-luna", ""));
        assert!(listed(&Value::Null).is_empty());
    }
    /// Shell scripts that speak like the two programs.
    #[cfg(unix)]
    #[test]
    fn asks_both_programs_and_never_waits_too_long() {
        use std::os::unix::fs::PermissionsExt;
        let dir = std::env::temp_dir().join(format!("blitz-cli-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let make = |file: &str, who, body: &str| {
            let exe = dir.join(file);
            std::fs::write(&exe, format!("#!/bin/sh\n{body}\n")).unwrap();
            std::fs::set_permissions(&exe, std::fs::Permissions::from_mode(0o755)).unwrap();
            Cli { who, exe, model: "m".into(), dir: dir.join("empty") }
        };
        use Source::{Claude, Codex};
        // the question has to arrive whole, on one line
        let claude = make("claude", Claude, r#"read -r q; case "$q" in *'mai họp nhé'*) echo '{"type":"system"}'; echo '{"type":"result","is_error":false,"result":"Mai họp nhé."}';; esac"#);
        let limit = make("limit", Claude, r#"read -r q; echo '{"type":"result","is_error":true,"result":"You have hit your limit"}'"#);
        let codex = make("codex", Codex, r#"read -r a; read -r b; read -r c; echo '{"id":0,"result":{}}'; case "$c" in *'"model":"m"'*) echo '{"id":1,"result":{"thread":{"id":"T7"}}}';; esac
read -r d; case "$d" in *'"threadId":"T7"'*) echo '{"method":"error","params":{"error":{"message":"again"},"willRetry":true}}'; echo '{"method":"item/completed","params":{"item":{"type":"agentMessage","text":"Mai họp nhé.","phase":"final_answer"}}}';; esac; sleep 30"#);
        let refused = make("refused", Codex, r#"read -r a; read -r b; read -r c; echo '{"id":1,"error":{"message":"not logged in"}}'"#);
        let (gone, stuck, out) = (make("gone", Claude, "exit 1"), make("stuck", Codex, "sleep 30"), make("out", Claude, r#"[ "$1 $2" = "auth status" ]"#));
        let go = |c: &Cli, r| c.run(r, &Task::Tidy { tone: Default::default(), strong: false }, "mai họp nhé", &[], Duration::from_millis(1500));
        assert_eq!(go(&claude, None).unwrap(), "Mai họp nhé.");
        assert_eq!(go(&claude, Some(claude.start().unwrap())).unwrap(), "Mai họp nhé.");
        // one that was started for something else is not used
        assert_eq!(go(&claude, Some(codex.start().unwrap())).unwrap(), "Mai họp nhé.");
        assert_eq!(go(&codex, Some(codex.start().unwrap())).unwrap(), "Mai họp nhé.");
        assert_eq!(go(&limit, None).unwrap_err(), "Claude Code: You have hit your limit");
        assert_eq!(go(&refused, None).unwrap_err(), "Codex: not logged in");
        assert!(go(&gone, None).unwrap_err().contains("signed in"));
        let t = Instant::now();
        assert!(go(&stuck, None).unwrap_err().contains("too long") && t.elapsed().as_secs() < 5);
        assert!(out.signed_in() && !gone.signed_in());
        std::fs::remove_dir_all(dir).ok();
    }
}

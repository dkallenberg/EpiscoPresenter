//! The parish library in a GitHub repository (instead of a shared online
//! folder).
//!
//! A shared folder (Google Drive, Dropbox, OneDrive) moves files one at a
//! time, in its own order, and never tells the sender whether everything
//! arrived: a service's plan can reach the presentation computer without
//! its texts. A Git repository moves **commits**: a service saved here goes
//! up as one commit (the plan and all its texts) and comes down on the other
//! computers whole, or not at all.
//!
//! The parish makes a private repository on GitHub once, and a key (a
//! fine-grained personal access token with *Contents: Read and write* on
//! that repository only). Each computer is given the repository and the
//! key; the app keeps a full copy of the repository on the computer, the
//! **mirror**, and works from it exactly as from a shared folder:
//! storage.rs treats the mirror as the parish library folder, and sync.rs,
//! handoff.rs and the rest are unchanged. No Git program is needed: the app
//! talks to GitHub's Git API over HTTPS ([`Http`]).
//!
//! Keeping the mirror and GitHub in step ([`Mirror::sync`]), every 15
//! seconds and soon after a save:
//!
//! 1. **Pull.** If the branch has moved on, the files that changed are
//!    downloaded, all of them, before any is put in place; if one cannot be
//!    fetched nothing changes here and it is tried again. A file changed
//!    both here and there takes theirs; ours is kept in `.conflicts/`.
//! 2. **Push.** Files changed here since the last sync go up as one commit,
//!    once nothing has changed for a couple of seconds (so a service's plan
//!    and texts, saved together, go together). If someone else pushed
//!    first, their commit is pulled and ours goes on top.
//!
//! Every version stays in the repository's history. Files over 50 MB stay
//! on this computer (GitHub refuses large files); the status says which.

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};
use std::sync::{Condvar, Mutex};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use base64::Engine as _;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use sha1::Digest;
use tauri::{AppHandle, Emitter, Manager, State};

use crate::drive::{local_path, save_private, stamp, walk, Stamp};
use crate::engine::Engine;

type CmdResult<T> = Result<T, String>;

const API: &str = "https://api.github.com";
const KEY_FILE: &str = "github-key.json";

/// Emitted when the connection or its sync changes (the dialog, the top bar
/// and the Services screen show it).
pub const EVENT: &str = "episco://github";

/// Files larger than this are not sent (GitHub refuses files over 100 MB
/// and warns above 50 MB).
const MAX_FILE: u64 = 50 * 1024 * 1024;

/// A key that may read the repository but not change it.
const NO_WRITE: &str = "GitHub refused the key: it may read the repository but not change it. \
On github.com, open the key (Settings → Developer settings → Fine-grained tokens) and set \
Repository permissions → Contents to Read and write.";
/// A file changed less than this long ago may still be being written, and
/// a save writes several files: nothing is sent until all are this old.
const SETTLE: Duration = Duration::from_secs(3);
/// A file dated more than this far ahead of the clock is not one being
/// written now (see [`Mirror::push`]).
const FUTURE_SLACK: Duration = Duration::from_secs(60);
/// "Open on another computer" marks (inuse.rs) are rewritten every 20
/// seconds; with Git each would be a commit, so a changed mark is sent at
/// most this often (it counts as current for 3 minutes).
const MARKS_EVERY: u64 = 90;
const MARKS_DIR: &str = "in-use/";
/// Where this computer keeps its own version of a file someone else
/// changed at the same time (not sent: a leading dot is never sent).
const CONFLICTS_DIR: &str = ".conflicts";

fn now() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0)
}

/// A file's Git object id (as GitHub gives it), from its contents.
pub fn blob_sha(bytes: &[u8]) -> String {
    let mut h = sha1::Sha1::new();
    h.update(format!("blob {}\0", bytes.len()).as_bytes());
    h.update(bytes);
    h.finalize().iter().map(|b| format!("{b:02x}")).collect()
}

/// The repository chosen on this computer (kept with the library settings).
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct GitHubLink {
    pub owner: String,
    pub repo: String,
    pub branch: String,
}

impl GitHubLink {
    pub fn name(&self) -> String {
        format!("{}/{}", self.owner, self.repo)
    }
}

/// `owner/repo`, `https://github.com/owner/repo(.git)` or
/// `git@github.com:owner/repo.git` as owner and repository.
pub fn parse_repo(text: &str) -> CmdResult<(String, String)> {
    let t = text.trim().trim_end_matches('/');
    let t = t.strip_suffix(".git").unwrap_or(t);
    let rest = ["https://github.com/", "http://github.com/", "github.com/", "git@github.com:", "www.github.com/"]
        .iter()
        .find_map(|p| t.strip_prefix(p))
        .or_else(|| t.strip_prefix("https://www.github.com/"))
        .unwrap_or(t);
    let mut parts = rest.split('/');
    let (Some(owner), Some(repo)) = (parts.next(), parts.next()) else {
        return Err("Enter the repository as owner/name, or paste its github.com address.".into());
    };
    let ok = |s: &str| !s.is_empty() && s.chars().all(|c| c.is_ascii_alphanumeric() || "-_.".contains(c));
    if !ok(owner) || !ok(repo) {
        return Err("Enter the repository as owner/name, or paste its github.com address.".into());
    }
    Ok((owner.to_string(), repo.to_string()))
}

// ---------------------------------------------------------------------------
// GitHub, as the mirror needs it
// ---------------------------------------------------------------------------

/// A commit's files: path → (object id, size).
#[derive(Debug, Clone, Default)]
pub struct RTree {
    pub tree: String,
    pub files: BTreeMap<String, (String, u64)>,
}

/// What the mirror asks of GitHub (a fake stands in for it in the tests).
pub trait Remote {
    /// The branch's newest commit; `None` for an empty repository.
    fn head(&self) -> Result<Option<String>, String>;
    /// A commit's tree, every file in it.
    fn tree(&self, commit: &str) -> Result<RTree, String>;
    /// A file's contents (`size` sets the time allowed).
    fn blob(&self, sha: &str, size: u64) -> Result<Vec<u8>, String>;
    /// Stores a file's contents; returns its object id.
    fn put_blob(&self, bytes: &[u8]) -> Result<String, String>;
    /// A tree: `base` with these paths set (`Some(id)`) or removed (`None`).
    fn put_tree(&self, base: &str, changes: &[(String, Option<String>)]) -> Result<String, String>;
    fn put_commit(&self, message: &str, tree: &str, parent: &str) -> Result<String, String>;
    /// Moves the branch to `commit`; `false` if it has moved on since (it
    /// is never forced).
    fn move_head(&self, commit: &str) -> Result<bool, String>;
    /// An empty repository's first commit (GitHub's Git API needs one).
    fn first_commit(&self) -> Result<(), String>;
}

fn quick() -> Duration {
    Duration::from_secs(45)
}

fn transfer_limit(bytes: u64) -> Duration {
    Duration::from_secs(60 + bytes / 25_000).min(Duration::from_secs(2 * 3600))
}

/// GitHub itself, with the parish's key.
pub struct Http {
    client: reqwest::blocking::Client,
    link: GitHubLink,
    key: String,
}

impl Http {
    pub fn new(link: GitHubLink, key: String) -> Self {
        let client = reqwest::blocking::Client::builder()
            .connect_timeout(Duration::from_secs(30))
            .user_agent("EpiscoPresenter")
            .build()
            .unwrap_or_else(|_| reqwest::blocking::Client::new());
        Http { client, link, key }
    }

    fn url(&self, rest: &str) -> String {
        format!("{API}/repos/{}/{}/{rest}", self.link.owner, self.link.repo)
    }

    fn req(&self, method: reqwest::Method, url: &str) -> reqwest::blocking::RequestBuilder {
        self.client
            .request(method, url)
            .bearer_auth(&self.key)
            .header("Accept", "application/vnd.github+json")
            .header("X-GitHub-Api-Version", "2022-11-28")
            .timeout(quick())
    }

    fn send(&self, r: reqwest::blocking::RequestBuilder) -> CmdResult<reqwest::blocking::Response> {
        r.send().map_err(|e| format!("could not reach GitHub: {e}"))
    }

    /// The response as JSON, or GitHub's message as the error.
    fn ok_json(resp: reqwest::blocking::Response) -> CmdResult<Value> {
        let status = resp.status();
        let text = resp.text().unwrap_or_default();
        let v: Value = serde_json::from_str(&text).unwrap_or(Value::Null);
        if status.is_success() {
            return Ok(v);
        }
        let msg = v.get("message").and_then(Value::as_str).unwrap_or("error").to_string();
        Err(match status.as_u16() {
            401 => "GitHub did not accept the key: it may have expired. Enter a new one in Parish library.".into(),
            403 if msg.contains("rate limit") => "GitHub is busy (rate limit): trying again shortly.".into(),
            403 if msg.contains("not accessible by personal access token") => NO_WRITE.into(),
            403 | 404 => format!(
                "GitHub: {msg} ({}). Check the repository's name and that the key may read and write its contents.",
                status.as_u16()
            ),
            n => format!("GitHub: {msg} ({n})"),
        })
    }

    fn get(&self, rest: &str) -> CmdResult<Value> {
        Self::ok_json(self.send(self.req(reqwest::Method::GET, &self.url(rest)))?)
    }

    fn post(&self, rest: &str, body: Value) -> CmdResult<Value> {
        Self::ok_json(self.send(self.req(reqwest::Method::POST, &self.url(rest)).json_body(&body))?)
    }

    /// The repository's details: its default branch, and whether the key
    /// may write to it.
    pub fn repository(&self) -> CmdResult<(String, bool)> {
        let v = Self::ok_json(self.send(self.req(reqwest::Method::GET, self.url("").trim_end_matches('/')))?)?;
        let branch = v.get("default_branch").and_then(Value::as_str).unwrap_or("main").to_string();
        let push = v.pointer("/permissions/push").and_then(Value::as_bool).unwrap_or(true);
        Ok((branch, push))
    }
}

/// `.json()` without reqwest's json feature.
trait JsonBody {
    fn json_body(self, v: &Value) -> Self;
}

impl JsonBody for reqwest::blocking::RequestBuilder {
    fn json_body(self, v: &Value) -> Self {
        self.header("Content-Type", "application/json").body(v.to_string())
    }
}

fn sha_of(v: &Value) -> CmdResult<String> {
    v.get("sha").and_then(Value::as_str).map(String::from).ok_or("GitHub sent no id".into())
}

impl Remote for Http {
    fn head(&self) -> Result<Option<String>, String> {
        let resp =
            self.send(self.req(reqwest::Method::GET, &self.url(&format!("git/ref/heads/{}", self.link.branch))))?;
        // An empty repository has no branch yet (409, or 404 for the ref).
        if matches!(resp.status().as_u16(), 404 | 409) {
            let (_, _) = self.repository()?;
            return Ok(None);
        }
        let v = Self::ok_json(resp)?;
        v.pointer("/object/sha")
            .and_then(Value::as_str)
            .map(|s| Some(s.to_string()))
            .ok_or("GitHub sent no commit".into())
    }

    fn tree(&self, commit: &str) -> Result<RTree, String> {
        let c = self.get(&format!("git/commits/{commit}"))?;
        let tree = c.pointer("/tree/sha").and_then(Value::as_str).ok_or("GitHub sent no tree")?.to_string();
        let t = self.get(&format!("git/trees/{tree}?recursive=1"))?;
        if t.get("truncated").and_then(Value::as_bool).unwrap_or(false) {
            return Err("The repository has too many files for GitHub to list at once.".into());
        }
        let files = t
            .get("tree")
            .and_then(Value::as_array)
            .into_iter()
            .flatten()
            .filter(|e| e.get("type").and_then(Value::as_str) == Some("blob"))
            .filter_map(|e| {
                let path = e.get("path")?.as_str()?.to_string();
                let sha = e.get("sha")?.as_str()?.to_string();
                Some((path, (sha, e.get("size").and_then(Value::as_u64).unwrap_or(0))))
            })
            .collect();
        Ok(RTree { tree, files })
    }

    fn blob(&self, sha: &str, size: u64) -> Result<Vec<u8>, String> {
        let resp = self.send(
            self.req(reqwest::Method::GET, &self.url(&format!("git/blobs/{sha}")))
                .header("Accept", "application/vnd.github.raw+json")
                .timeout(transfer_limit(size)),
        )?;
        if !resp.status().is_success() {
            return Self::ok_json(resp).map(|_| Vec::new());
        }
        resp.bytes().map(|b| b.to_vec()).map_err(|e| format!("could not download from GitHub: {e}"))
    }

    fn put_blob(&self, bytes: &[u8]) -> Result<String, String> {
        let body = serde_json::json!({
            "content": base64::engine::general_purpose::STANDARD.encode(bytes),
            "encoding": "base64",
        });
        let resp = self.send(
            self.req(reqwest::Method::POST, &self.url("git/blobs"))
                .timeout(transfer_limit(bytes.len() as u64 * 4 / 3))
                .json_body(&body),
        )?;
        sha_of(&Self::ok_json(resp)?)
    }

    fn put_tree(&self, base: &str, changes: &[(String, Option<String>)]) -> Result<String, String> {
        let tree: Vec<Value> = changes
            .iter()
            .map(|(path, sha)| serde_json::json!({ "path": path, "mode": "100644", "type": "blob", "sha": sha }))
            .collect();
        sha_of(&self.post("git/trees", serde_json::json!({ "base_tree": base, "tree": tree }))?)
    }

    fn put_commit(&self, message: &str, tree: &str, parent: &str) -> Result<String, String> {
        sha_of(&self.post("git/commits", serde_json::json!({ "message": message, "tree": tree, "parents": [parent] }))?)
    }

    fn move_head(&self, commit: &str) -> Result<bool, String> {
        let resp = self.send(
            self.req(reqwest::Method::PATCH, &self.url(&format!("git/refs/heads/{}", self.link.branch)))
                .json_body(&serde_json::json!({ "sha": commit, "force": false })),
        )?;
        // 422: not a fast-forward (someone else's commit came first).
        if resp.status().as_u16() == 422 {
            return Ok(false);
        }
        Self::ok_json(resp).map(|_| true)
    }

    fn first_commit(&self) -> Result<(), String> {
        let text = "The parish library for EpiscoBulletin and EpiscoPresenter.\n\nKept in step by the apps: please do not edit these files here.\n";
        let body = serde_json::json!({
            "message": "Parish library",
            "content": base64::engine::general_purpose::STANDARD.encode(text),
        });
        let resp = self.send(self.req(reqwest::Method::PUT, &self.url("contents/README.md")).json_body(&body))?;
        Self::ok_json(resp).map(|_| ())
    }
}

// ---------------------------------------------------------------------------
// The mirror
// ---------------------------------------------------------------------------

/// A file as last in step: its object id, and the local file's stamp then.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Known {
    pub sha: String,
    pub local: Option<Stamp>,
}

/// What the mirror remembers between syncs (kept beside it).
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct Mirror {
    /// "owner/repo@branch", so a copy is never mixed with another's.
    pub repo: String,
    /// The commit this copy is in step with.
    pub head: Option<String>,
    /// Its tree.
    pub tree: Option<String>,
    pub files: BTreeMap<String, Known>,
    /// The first copy is made.
    pub ready: bool,
    /// When a changed "open on another computer" mark was last sent.
    #[serde(default)]
    pub marks_at: u64,
    /// What went wrong or needs saying after the last sync.
    #[serde(skip)]
    pub problems: Vec<String>,
}

/// How a sync went.
#[derive(Debug, Clone, Copy, Default, PartialEq, Serialize)]
pub struct Outcome {
    /// Files written or removed here.
    pub received: usize,
    /// Files sent to GitHub (or removed there).
    pub sent: usize,
    /// Files changed both here and there (theirs kept; ours in .conflicts).
    pub conflicts: usize,
}

enum Pushed {
    Nothing,
    /// A save here is still being written: sent next time.
    Waiting,
    Done,
    /// Someone else's commit came first: pull, then try again.
    Behind,
}

fn is_mark(rel: &str) -> bool {
    rel.starts_with(MARKS_DIR)
}

/// Whether a path in the repository is one the mirror keeps (never one
/// with a hidden or temporary part).
fn kept(rel: &str) -> bool {
    rel.split('/').all(|p| !crate::drive::skipped(p) && !p.is_empty() && p != "." && p != "..")
}

/// "services/2026-11-22-1030-…" for a path inside a service (or template),
/// else the path itself: what a commit message names.
fn unit(rel: &str) -> String {
    let parts: Vec<&str> = rel.split('/').collect();
    match parts.as_slice() {
        [top @ ("services" | "templates"), name, ..] => format!("{top}/{name}"),
        [top, _, ..] => top.to_string(),
        _ => rel.to_string(),
    }
}

impl Mirror {
    pub fn new(repo: &str) -> Mirror {
        Mirror { repo: repo.to_string(), ..Default::default() }
    }

    /// Brings the copy at `dir` and GitHub into step; `who` names the
    /// commits. `settle`: wait for a save to finish (not when quitting).
    pub fn sync(&mut self, remote: &dyn Remote, dir: &Path, who: &str, settle: bool) -> Result<Outcome, String> {
        std::fs::create_dir_all(dir).map_err(|e| e.to_string())?;
        self.problems.clear();
        let mut out = Outcome::default();
        for n in 0..4 {
            self.pull(remote, dir, &mut out)?;
            self.ready = true;
            match self.push(remote, dir, who, settle, &mut out)? {
                Pushed::Behind if n == 3 => self.problems.push(
                    "GitHub would not take this computer's changes on top of the newest version (tried 4 times); trying again shortly"
                        .into(),
                ),
                Pushed::Behind => continue,
                Pushed::Nothing | Pushed::Waiting | Pushed::Done => break,
            }
        }
        Ok(out)
    }

    /// The branch's new commits, brought here whole.
    fn pull(&mut self, remote: &dyn Remote, dir: &Path, out: &mut Outcome) -> Result<(), String> {
        let Some(head) = remote.head()? else {
            // An empty repository: our files make its first commit (push).
            self.head = None;
            self.tree = None;
            return Ok(());
        };
        if self.head.as_deref() == Some(head.as_str()) {
            return Ok(());
        }
        let theirs = remote.tree(&head)?;
        struct Take {
            rel: String,
            sha: String,
            size: u64,
            conflict: bool,
        }
        let mut take = Vec::new();
        let mut in_step = Vec::new();
        for (rel, (sha, size)) in theirs.files.iter().filter(|(r, _)| kept(r)) {
            let known = self.files.get(rel);
            if known.is_some_and(|k| &k.sha == sha) {
                continue; // unchanged there (a change here is pushed)
            }
            let path = local_path(dir, rel);
            let here = stamp(&path);
            if here.is_some() {
                // Already the same here (e.g. a computer that had the files).
                if std::fs::read(&path).ok().map(|b| blob_sha(&b)).as_deref() == Some(sha.as_str()) {
                    in_step.push((rel.clone(), sha.clone(), here));
                    continue;
                }
            }
            // Changed there; if changed here too, theirs is taken and ours
            // put aside.
            let conflict = here.is_some() && known.is_none_or(|k| k.local != here);
            take.push(Take { rel: rel.clone(), sha: sha.clone(), size: *size, conflict });
        }
        // Everything first, then all of it put in place: a service comes
        // whole or not at all.
        let mut staged: Vec<(PathBuf, PathBuf)> = Vec::new();
        let clean = |staged: &[(PathBuf, PathBuf)]| staged.iter().for_each(|(t, _)| drop(std::fs::remove_file(t)));
        for t in &take {
            crate::splash::file(&t.rel);
            let got = remote.blob(&t.sha, t.size).and_then(|b| {
                if blob_sha(&b) != t.sha {
                    return Err(format!("{} arrived damaged", t.rel));
                }
                let path = local_path(dir, &t.rel);
                if let Some(d) = path.parent() {
                    std::fs::create_dir_all(d).map_err(|e| e.to_string())?;
                }
                let tmp = path.with_file_name(format!(
                    "{}.episco-incoming.tmp",
                    path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default()
                ));
                std::fs::write(&tmp, &b).map_err(|e| format!("could not save {}: {e}", path.display()))?;
                Ok((tmp, path))
            });
            match got {
                Ok(pair) => staged.push(pair),
                Err(e) => {
                    clean(&staged);
                    return Err(format!("{}: {e} (nothing changed here; trying again shortly)", t.rel));
                }
            }
        }
        let aside = dir.join(CONFLICTS_DIR).join(now().to_string());
        for (t, (tmp, path)) in take.iter().zip(&staged) {
            if t.conflict {
                let keep = local_path(&aside, &t.rel);
                if let Some(d) = keep.parent() {
                    let _ = std::fs::create_dir_all(d);
                }
                let _ = std::fs::copy(path, &keep);
                out.conflicts += 1;
                self.problems.push(format!(
                    "{} was changed here and on another computer at the same time: theirs is kept, this computer's is in {}",
                    t.rel,
                    keep.display()
                ));
            }
            if let Err(e) = std::fs::rename(tmp, path) {
                clean(&staged);
                return Err(format!("could not save {}: {e}", path.display()));
            }
            self.files.insert(t.rel.clone(), Known { sha: t.sha.clone(), local: stamp(path) });
            out.received += 1;
        }
        for (rel, sha, here) in in_step {
            self.files.insert(rel, Known { sha, local: here });
        }
        // Removed there: removed here, unless changed here (then sent again).
        let gone: Vec<String> = self.files.keys().filter(|r| !theirs.files.contains_key(*r)).cloned().collect();
        for rel in gone {
            let k = self.files.remove(&rel).unwrap_or_default();
            let path = local_path(dir, &rel);
            if k.local.is_some() && stamp(&path) == k.local {
                let _ = std::fs::remove_file(&path);
                out.received += 1;
            }
        }
        self.head = Some(head);
        self.tree = Some(theirs.tree);
        Ok(())
    }

    /// The files changed here, as one commit.
    fn push(
        &mut self,
        remote: &dyn Remote,
        dir: &Path,
        who: &str,
        settle: bool,
        out: &mut Outcome,
    ) -> Result<Pushed, String> {
        let ours = walk(dir);
        let now_ns = SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_nanos()).unwrap_or(0);
        let young = now_ns.saturating_sub(if settle { SETTLE.as_nanos() } else { 0 });
        // A file dated well ahead of this computer's clock (the clock was
        // once set ahead, or the file came from a computer whose clock was)
        // is not being written now: waiting for it would hold every change
        // here back for good.
        let ahead = now_ns + FUTURE_SLACK.as_nanos();
        let mut changed: Vec<(String, Vec<u8>, String, Stamp)> = Vec::new();
        let mut waiting = false;
        for (rel, s) in &ours {
            let known = self.files.get(rel);
            if known.is_some_and(|k| k.local == Some(*s)) || !kept(rel) {
                continue;
            }
            if s.0 > young && s.0 <= ahead {
                if !waiting {
                    self.problems.push(format!("{rel} is still being saved: this computer's changes go once it is done"));
                }
                waiting = true;
                continue;
            }
            if s.1 > MAX_FILE {
                self.problems
                    .push(format!("{rel} is too large for GitHub ({} MB) and stays on this computer", s.1 >> 20));
                continue;
            }
            if is_mark(rel) && known.is_some() && settle && now() < self.marks_at + MARKS_EVERY {
                continue;
            }
            let bytes = match std::fs::read(local_path(dir, rel)) {
                Ok(b) => b,
                Err(e) => {
                    self.problems.push(format!("{rel} could not be read on this computer ({e}) and was not sent"));
                    continue;
                }
            };
            let sha = blob_sha(&bytes);
            if let Some(k) = known.filter(|k| k.sha == sha) {
                let k = Known { local: Some(*s), ..k.clone() };
                self.files.insert(rel.clone(), k);
                continue; // touched, not changed
            }
            changed.push((rel.clone(), bytes, sha, *s));
        }
        let deleted: Vec<String> = self
            .files
            .iter()
            .filter(|(r, k)| k.local.is_some() && !ours.contains_key(*r))
            .map(|(r, _)| r.clone())
            .collect();
        if waiting {
            // Part of a save is still being written: all of it goes next time.
            return Ok(Pushed::Waiting);
        }
        if changed.is_empty() && deleted.is_empty() {
            return Ok(Pushed::Nothing);
        }
        let (Some(head), Some(base)) = (self.head.clone(), self.tree.clone()) else {
            remote.first_commit()?;
            return Ok(Pushed::Behind);
        };
        let mut entries = Vec::new();
        for (rel, bytes, sha, _) in &changed {
            let id = remote.put_blob(bytes)?;
            if &id != sha {
                return Err(format!("GitHub stored {rel} differently ({id})"));
            }
            entries.push((rel.clone(), Some(id)));
        }
        entries.extend(deleted.iter().map(|r| (r.clone(), None)));
        let tree = remote.put_tree(&base, &entries)?;
        let commit = remote.put_commit(&message(who, &entries), &tree, &head)?;
        if !remote.move_head(&commit)? {
            return Ok(Pushed::Behind);
        }
        self.head = Some(commit);
        self.tree = Some(tree);
        if changed.iter().any(|(r, ..)| is_mark(r)) || deleted.iter().any(|r| is_mark(r)) {
            self.marks_at = now();
        }
        for (rel, _, sha, s) in changed {
            self.files.insert(rel, Known { sha, local: Some(s) });
        }
        for rel in &deleted {
            self.files.remove(rel);
        }
        out.sent += entries.len();
        Ok(Pushed::Done)
    }

    /// Services and templates with changes here not yet on GitHub
    /// ("services/2026-11-22-…"), and how many files in all.
    pub fn unsent(&self, dir: &Path) -> (BTreeSet<String>, usize) {
        let ours = walk(dir);
        let mut units = BTreeSet::new();
        let mut n = 0;
        for (rel, s) in &ours {
            if !kept(rel) || is_mark(rel) || s.1 > MAX_FILE {
                continue;
            }
            if self.files.get(rel).is_none_or(|k| k.local != Some(*s)) {
                units.insert(unit(rel));
                n += 1;
            }
        }
        for (rel, k) in &self.files {
            if k.local.is_some() && !ours.contains_key(rel) && !is_mark(rel) {
                units.insert(unit(rel));
                n += 1;
            }
        }
        (units, n)
    }
}

/// "Rector: services/2026-11-22-1030-… (3 files)".
fn message(who: &str, entries: &[(String, Option<String>)]) -> String {
    let units: BTreeSet<String> = entries.iter().map(|(r, _)| unit(r)).collect();
    let mut what: Vec<&str> = units.iter().map(String::as_str).take(3).collect();
    if units.len() > 3 {
        what.push("…");
    }
    let who = if who.trim().is_empty() { "EpiscoBulletin" } else { who.trim() };
    let n = entries.len();
    format!("{who}: {} ({n} file{})", what.join(", "), if n == 1 { "" } else { "s" })
}

/// Whether the key may change the repository, tried with a real write: on
/// an empty repository its first commit (the first sync would make it), else
/// a file's contents no commit names (GitHub drops it later). GitHub's own
/// answer to "may this account push?" says nothing about the key.
/// Returns whether the repository holds no parish library yet: empty, or
/// only files GitHub can add when it is made (README, licence), never a
/// folder.
fn check_write(remote: &dyn Remote) -> Result<bool, String> {
    let head = remote.head()?;
    let empty = head.is_none();
    let fresh = match &head {
        None => true,
        Some(c) => remote.tree(c)?.files.keys().all(|p| !p.contains('/')),
    };
    let tried = if empty {
        remote.first_commit()
    } else {
        remote.put_blob(b"EpiscoPresenter: may this key write?\n").map(|_| ())
    };
    tried.map_err(|e| if e.contains("(403)") || e.contains("(404)") { NO_WRITE.to_string() } else { e })?;
    Ok(fresh)
}

/// Moving to a new repository (see [`check_write`]) from another parish library folder (Google
/// Drive's copy, or a shared folder): copies that folder's files into the
/// repository's copy here, so the first sync sends this computer's library,
/// services and templates. Files already there are replaced. Returns how
/// many files were copied.
fn seed(from: &Path, to: &Path) -> Result<usize, String> {
    let mut n = 0;
    for rel in walk(from).keys() {
        if !kept(rel) || is_mark(rel) {
            continue;
        }
        let dest = local_path(to, rel);
        if let Some(parent) = dest.parent() {
            std::fs::create_dir_all(parent).map_err(|e| format!("could not make {}: {e}", parent.display()))?;
        }
        std::fs::copy(local_path(from, rel), &dest).map_err(|e| format!("could not copy {rel}: {e}"))?;
        n += 1;
    }
    Ok(n)
}

// ---------------------------------------------------------------------------
// Running it
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
struct Key {
    key: String,
}

fn key_path(app: &AppHandle) -> CmdResult<PathBuf> {
    Ok(crate::drive::config_dir(app)?.join(KEY_FILE))
}

fn load_key(app: &AppHandle) -> Option<String> {
    let text = std::fs::read_to_string(key_path(app).ok()?).ok()?;
    serde_json::from_str::<Key>(&text).ok().map(|k| k.key).filter(|k| !k.trim().is_empty())
}

/// Where this computer keeps its copy of a repository.
pub fn mirror_dir(app: &AppHandle, link: &GitHubLink) -> CmdResult<PathBuf> {
    let safe: String = format!("{}-{}", link.owner, link.repo)
        .chars()
        .filter(|c| c.is_ascii_alphanumeric() || "-_.".contains(*c))
        .collect();
    Ok(app.path().app_local_data_dir().map_err(|e| e.to_string())?.join("github").join(safe))
}

fn state_path(dir: &Path) -> PathBuf {
    dir.with_extension("state.json")
}

#[derive(Debug, Clone, Default, Serialize)]
pub struct GitHubStatus {
    /// A key is saved on this computer.
    pub key: bool,
    /// "owner/repo", when one is in use.
    pub repo: Option<String>,
    /// The first copy is made.
    pub ready: bool,
    /// When the last sync finished (seconds since 1970).
    pub at: Option<u64>,
    pub error: Option<String>,
    /// Things to know from the last sync (conflicts, files too large).
    pub notes: Vec<String>,
    pub last: Outcome,
    pub busy: bool,
    /// Services and templates with changes not yet on GitHub
    /// (e.g. "services/2026-11-22-1030-…").
    pub unsent: Vec<String>,
    /// Files not yet on GitHub, in all.
    pub unsent_files: usize,
}

static STATUS: Mutex<Option<GitHubStatus>> = Mutex::new(None);
static RUNNING: Mutex<()> = Mutex::new(());

fn set_status(app: &AppHandle, f: impl FnOnce(&mut GitHubStatus)) {
    {
        let mut s = STATUS.lock().unwrap_or_else(|e| e.into_inner());
        f(s.get_or_insert_with(Default::default));
    }
    let _ = app.emit(EVENT, ());
}

/// Whether the copy of the repository is ready to work from.
pub fn mirror_ready() -> bool {
    STATUS.lock().unwrap_or_else(|e| e.into_inner()).as_ref().is_some_and(|s| s.ready)
}

/// One sync, if a repository is chosen and a key saved. `settle`: wait for
/// a save in progress (false when quitting).
pub fn run(app: &AppHandle, settle: bool) -> CmdResult<Option<Outcome>> {
    let settings = crate::storage::settings();
    let Some(link) = settings.github.clone() else { return Ok(None) };
    let Some(key) = load_key(app) else { return Ok(None) };
    let _one = RUNNING.lock().unwrap_or_else(|e| e.into_inner());
    let dir = mirror_dir(app, &link)?;
    let state = state_path(&dir);
    let id = format!("{}@{}", link.name(), link.branch);
    let mut m: Mirror = std::fs::read_to_string(&state)
        .ok()
        .and_then(|s| serde_json::from_str(&s).ok())
        .filter(|m: &Mirror| m.repo == id)
        .unwrap_or_else(|| Mirror::new(&id));
    if m.ready {
        set_status(app, |s| s.ready = true);
    }
    set_status(app, |s| s.busy = true);
    let remote = Http::new(link, key);
    let result = m.sync(&remote, &dir, &settings.name, settle);
    let _ = std::fs::write(&state, serde_json::to_string(&m).unwrap_or_default());
    let (unsent, unsent_files) = m.unsent(&dir);
    let ready = m.ready;
    let notes = m.problems.clone();
    set_status(app, |s| {
        s.busy = false;
        s.ready = s.ready || ready;
        s.notes = notes;
        s.unsent = unsent.into_iter().collect();
        s.unsent_files = unsent_files;
        match &result {
            Ok(o) => {
                s.at = Some(now());
                s.error = None;
                s.last = *o;
            }
            Err(e) => s.error = Some(e.clone()),
        }
    });
    let outcome = result?;
    if outcome.received > 0 {
        // Bring this computer's library copy along, and let the Services
        // screen look again.
        crate::sync::soon();
        let _ = app.emit(crate::sync::LIBRARY_EVENT, ());
    }
    Ok(Some(outcome))
}

static NUDGE: (Mutex<bool>, Condvar) = (Mutex::new(false), Condvar::new());

/// Asks for a sync in a moment (after something was saved here).
pub fn soon() {
    let (flag, wake) = &NUDGE;
    *flag.lock().unwrap_or_else(|e| e.into_inner()) = true;
    wake.notify_one();
}

const EVERY: Duration = Duration::from_secs(15);

/// Syncs at start-up, every 15 seconds and soon after a change here.
pub fn spawn(app: AppHandle) {
    std::thread::spawn(move || loop {
        if let Err(e) = run(&app, true) {
            tracing::warn!("GitHub sync: {e}");
        }
        let (flag, wake) = &NUDGE;
        let guard = flag.lock().unwrap_or_else(|e| e.into_inner());
        let (mut nudged, _) = wake.wait_timeout_while(guard, EVERY, |n| !*n).unwrap_or_else(|e| e.into_inner());
        let was = *nudged;
        *nudged = false;
        drop(nudged);
        if was {
            // Let the save finish (the plan and all its texts).
            std::thread::sleep(SETTLE + Duration::from_secs(1));
        }
    });
}

/// Whether everything saved on this computer is on GitHub (`None` when the
/// library is not a GitHub repository). Brings the library copy into the
/// repository's copy first, so its changes count.
pub fn pending(app: &AppHandle) -> Option<crate::drive::Pending> {
    let link = crate::storage::settings().github?;
    if let Err(e) = crate::sync::run(app) {
        tracing::warn!("library sync: {e}");
    }
    let (error, notes) = {
        let s = STATUS.lock().unwrap_or_else(|e| e.into_inner());
        let notes = s.as_ref().map(|s| s.notes.clone()).unwrap_or_default();
        let error = if load_key(app).is_none() {
            Some("No GitHub key is saved on this computer.".to_string())
        } else {
            s.as_ref().and_then(|s| s.error.clone())
        };
        (error, notes)
    };
    let none = |unsent, busy, error| {
        Some(crate::drive::Pending { to: "GitHub", unsent, busy, error, notes: notes.clone() })
    };
    let Ok(dir) = mirror_dir(app, &link) else {
        return none(0, false, error);
    };
    // A sync running now is still sending.
    let Ok(_one) = RUNNING.try_lock() else {
        return none(1, true, error);
    };
    let id = format!("{}@{}", link.name(), link.branch);
    let m: Mirror = std::fs::read_to_string(state_path(&dir))
        .ok()
        .and_then(|s| serde_json::from_str(&s).ok())
        .filter(|m: &Mirror| m.repo == id)
        .unwrap_or_else(|| Mirror::new(&id));
    let (_, unsent) = m.unsent(&dir);
    if unsent > 0 {
        soon();
    }
    none(unsent, false, error)
}

/// On quitting: send what is waiting, without waiting for it to settle.
pub fn flush(app: &AppHandle) {
    let waiting = STATUS.lock().unwrap_or_else(|e| e.into_inner()).as_ref().is_some_and(|s| s.unsent_files > 0);
    if crate::storage::settings().github.is_some() && waiting {
        if let Err(e) = run(app, false) {
            tracing::warn!("GitHub sync on quitting: {e}");
        }
    }
}

// ---------------------------------------------------------------------------
// Commands
// ---------------------------------------------------------------------------

#[tauri::command]
pub fn github_status(app: AppHandle) -> GitHubStatus {
    let mut s = STATUS.lock().unwrap_or_else(|e| e.into_inner()).clone().unwrap_or_default();
    s.key = load_key(&app).is_some();
    s.repo = crate::storage::settings().github.map(|g| g.name());
    s
}

/// Uses a GitHub repository as the parish library: checks the key can
/// write to it, saves the key (if a new one is given) and switches to it.
/// A new repository is filled from the library folder used until now.
#[tauri::command]
pub async fn github_connect(
    app: AppHandle,
    engine: State<'_, Engine>,
    repo: String,
    key: Option<String>,
    user: String,
) -> CmdResult<crate::storage::StorageInfo> {
    let (owner, name) = parse_repo(&repo)?;
    let key = match key.map(|k| k.trim().to_string()).filter(|k| !k.is_empty()) {
        Some(k) => k,
        None => load_key(&app).ok_or("Enter the repository's key (a GitHub access token).")?,
    };
    let probe = GitHubLink { owner: owner.clone(), repo: name.clone(), branch: String::new() };
    let k = key.clone();
    let (link, fresh) = tauri::async_runtime::spawn_blocking(move || {
        let (branch, push) = Http::new(probe, k.clone()).repository()?;
        if !push {
            return Err(NO_WRITE.to_string());
        }
        let link = GitHubLink { owner, repo: name, branch };
        let fresh = check_write(&Http::new(link.clone(), k))?;
        Ok::<_, String>((link, fresh))
    })
    .await
    .map_err(|e| e.to_string())??;
    save_private(&key_path(&app)?, &serde_json::to_string(&Key { key }).map_err(|e| e.to_string())?)?;
    let dir = mirror_dir(&app, &link)?;
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    let old = crate::storage::settings().folder.filter(|f| *f != dir && f.is_dir());
    if let (true, Some(old)) = (fresh, old) {
        // This computer's last changes go to the old folder first, then all
        // of it comes here.
        let (a, d, from) = (app.clone(), dir.clone(), old.clone());
        let n = tauri::async_runtime::spawn_blocking(move || {
            if let Err(e) = crate::sync::run(&a) {
                tracing::warn!("library sync before moving to GitHub: {e}");
            }
            seed(&from, &d)
        })
        .await
        .map_err(|e| e.to_string())??;
        tracing::info!("moving to GitHub: {n} file(s) copied from {}", old.display());
    }
    set_status(&app, |s| {
        s.ready = false;
        s.error = None;
        s.at = None;
    });
    let info = crate::storage::apply(
        &app,
        engine.inner(),
        crate::storage::StorageSettings {
            folder: Some(dir),
            name: user.trim().to_string(),
            drive: None,
            github: Some(link),
        },
    )?;
    soon();
    Ok(info)
}

/// Removes the key from this computer (the copy of the library stays).
#[tauri::command]
pub fn github_forget_key(app: AppHandle) -> CmdResult<()> {
    let path = key_path(&app)?;
    if path.exists() {
        std::fs::remove_file(&path).map_err(|e| e.to_string())?;
    }
    let _ = app.emit(EVENT, ());
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::RefCell;

    type Commit = (String, Option<String>, String);

    /// A repository in memory: commits are (tree, parent), trees are maps.
    #[derive(Default)]
    struct Fake {
        blobs: RefCell<BTreeMap<String, Vec<u8>>>,
        trees: RefCell<BTreeMap<String, BTreeMap<String, String>>>,
        /// Commit → (tree, parent, message).
        commits: RefCell<BTreeMap<String, Commit>>,
        head: RefCell<Option<String>>,
        /// Ids the fake refuses to send (a failed download).
        refuse: RefCell<BTreeSet<String>>,
        /// The key may read but not write.
        read_only: RefCell<bool>,
        n: RefCell<u64>,
    }

    impl Fake {
        fn next(&self, kind: &str) -> String {
            *self.n.borrow_mut() += 1;
            format!("{kind}{}", self.n.borrow())
        }
        /// Another computer commits these files (None removes).
        fn commit(&self, files: &[(&str, Option<&str>)]) -> String {
            let head = self.head.borrow().clone();
            let base = head.as_ref().map(|h| self.commits.borrow()[h].0.clone());
            let changes: Vec<(String, Option<String>)> =
                files.iter().map(|(p, t)| (p.to_string(), t.map(|t| self.put_blob(t.as_bytes()).unwrap()))).collect();
            let tree = self.put_tree(base.as_deref().unwrap_or(""), &changes).unwrap();
            let c = self.next("c");
            self.commits.borrow_mut().insert(c.clone(), (tree, head, "other".into()));
            *self.head.borrow_mut() = Some(c.clone());
            c
        }
        fn file(&self, path: &str) -> Option<String> {
            let head = self.head.borrow().clone()?;
            let tree = self.commits.borrow()[&head].0.clone();
            let sha = self.trees.borrow()[&tree].get(path)?.clone();
            Some(String::from_utf8_lossy(&self.blobs.borrow()[&sha]).into_owned())
        }
        fn count(&self) -> usize {
            self.commits.borrow().len()
        }
        fn last_message(&self) -> String {
            let head = self.head.borrow().clone().unwrap();
            self.commits.borrow()[&head].2.clone()
        }
    }

    impl Remote for Fake {
        fn head(&self) -> Result<Option<String>, String> {
            Ok(self.head.borrow().clone())
        }
        fn tree(&self, commit: &str) -> Result<RTree, String> {
            let tree = self.commits.borrow()[commit].0.clone();
            let files = self.trees.borrow()[&tree]
                .iter()
                .map(|(p, s)| (p.clone(), (s.clone(), self.blobs.borrow()[s].len() as u64)))
                .collect();
            Ok(RTree { tree, files })
        }
        fn blob(&self, sha: &str, _size: u64) -> Result<Vec<u8>, String> {
            if self.refuse.borrow().contains(sha) {
                return Err("timed out".into());
            }
            self.blobs.borrow().get(sha).cloned().ok_or("no such blob".into())
        }
        fn put_blob(&self, bytes: &[u8]) -> Result<String, String> {
            if *self.read_only.borrow() {
                return Err("GitHub: Resource not accessible by personal access token (403). Check …".into());
            }
            let sha = blob_sha(bytes);
            self.blobs.borrow_mut().insert(sha.clone(), bytes.to_vec());
            Ok(sha)
        }
        fn put_tree(&self, base: &str, changes: &[(String, Option<String>)]) -> Result<String, String> {
            let mut t = self.trees.borrow().get(base).cloned().unwrap_or_default();
            for (p, s) in changes {
                match s {
                    Some(s) => t.insert(p.clone(), s.clone()),
                    None => t.remove(p),
                };
            }
            let id = self.next("t");
            self.trees.borrow_mut().insert(id.clone(), t);
            Ok(id)
        }
        fn put_commit(&self, message: &str, tree: &str, parent: &str) -> Result<String, String> {
            let c = self.next("c");
            self.commits.borrow_mut().insert(c.clone(), (tree.into(), Some(parent.into()), message.into()));
            Ok(c)
        }
        fn move_head(&self, commit: &str) -> Result<bool, String> {
            let parent = self.commits.borrow()[commit].1.clone();
            if parent != *self.head.borrow() {
                return Ok(false);
            }
            *self.head.borrow_mut() = Some(commit.into());
            Ok(true)
        }
        fn first_commit(&self) -> Result<(), String> {
            if *self.read_only.borrow() {
                return Err("GitHub: Resource not accessible by personal access token (403). Check …".into());
            }
            if self.head.borrow().is_none() {
                self.commit(&[("README.md", Some("Parish library"))]);
            }
            Ok(())
        }
    }

    fn tmp(name: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("episco-github-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        d
    }

    /// Writes a file here, dated a little in the past (a finished save).
    fn put_here(dir: &Path, rel: &str, text: &str) {
        let p = local_path(dir, rel);
        std::fs::create_dir_all(p.parent().unwrap()).unwrap();
        std::fs::write(&p, text).unwrap();
        let f = std::fs::File::options().write(true).open(&p).unwrap();
        f.set_modified(SystemTime::now() - Duration::from_secs(10)).unwrap();
    }

    fn read_here(dir: &Path, rel: &str) -> Option<String> {
        std::fs::read_to_string(local_path(dir, rel)).ok()
    }

    const PLAN: &str = "services/2026-11-22-1030/service.toml";
    const TEXT: &str = "services/2026-11-22-1030/liturgies/opening-acclamation-2.ewm";

    #[test]
    fn a_key_that_cannot_write_is_turned_down() {
        let gh = Fake::default();
        *gh.read_only.borrow_mut() = true;
        assert_eq!(check_write(&gh).unwrap_err(), NO_WRITE);
        assert_eq!(gh.count(), 0);
        // One that can: an empty repository gets its first commit, once,
        // and is still new (only a README) until a library is in it.
        *gh.read_only.borrow_mut() = false;
        assert!(check_write(&gh).unwrap());
        assert_eq!(gh.count(), 1);
        assert!(check_write(&gh).unwrap());
        assert_eq!(gh.count(), 1);
        gh.commit(&[("library/hymn-436.ewm", Some("hymn"))]);
        assert!(!check_write(&gh).unwrap());
    }

    #[test]
    fn moving_from_google_drive_fills_the_repository() {
        let drive = tmp("seed-from");
        let here = tmp("seed-to");
        put_here(&drive, PLAN, "plan");
        put_here(&drive, TEXT, "text");
        put_here(&drive, "library/hymn-436.ewm", "hymn");
        put_here(&drive, "in-use/rector.json", "open");
        put_here(&drive, ".conflicts/old.ewm", "conflict");
        // Left from an earlier try: replaced.
        put_here(&here, "library/hymn-436.ewm", "stale");
        assert_eq!(seed(&drive, &here).unwrap(), 3);
        assert_eq!(read_here(&here, PLAN).as_deref(), Some("plan"));
        assert_eq!(read_here(&here, "library/hymn-436.ewm").as_deref(), Some("hymn"));
        assert_eq!(read_here(&here, "in-use/rector.json"), None);
        assert_eq!(read_here(&here, ".conflicts/old.ewm"), None);
        // The first sync sends all of it, on top of the first commit.
        let gh = Fake::default();
        check_write(&gh).unwrap();
        let mut m = Mirror::new("stjames/library@main");
        m.sync(&gh, &here, "Rector", false).unwrap();
        assert_eq!(gh.file(PLAN).as_deref(), Some("plan"));
        assert_eq!(gh.file(TEXT).as_deref(), Some("text"));
        assert_eq!(gh.file("library/hymn-436.ewm").as_deref(), Some("hymn"));
        assert!(gh.file("README.md").is_some());
    }

    #[test]
    fn object_ids_and_repository_names() {
        // `git hash-object` of "hello\n".
        assert_eq!(blob_sha(b"hello\n"), "ce013625030ba8dba906f756967f9e9ca394464a");
        for t in [
            "stjames/library",
            "https://github.com/stjames/library",
            "https://github.com/stjames/library.git/",
            "git@github.com:stjames/library.git",
        ] {
            assert_eq!(parse_repo(t).unwrap(), ("stjames".to_string(), "library".to_string()), "{t}");
        }
        assert!(parse_repo("library").is_err());
        assert!(parse_repo("st james/library").is_err());
        assert_eq!(unit(TEXT), "services/2026-11-22-1030");
        assert_eq!(unit("library/hymn-436.ewm"), "library");
        assert_eq!(unit("parish.json"), "parish.json");
    }

    #[test]
    fn a_service_goes_up_and_comes_down_whole() {
        let gh = Fake::default();
        let (pc, mac) = (tmp("pc"), tmp("mac"));
        let (mut p, mut m) = (Mirror::new("r"), Mirror::new("r"));

        // The PC has the library; the repository is empty: the first
        // commit is made for it, then everything goes up in one commit.
        put_here(&pc, "parish.json", "{}");
        put_here(&pc, "library/hymn-436.ewm", "Lift up your heads");
        let o = p.sync(&gh, &pc, "Rector", true).unwrap();
        assert_eq!(o.sent, 2);
        assert_eq!(gh.count(), 2, "README, then the library in one commit");
        assert!(gh.last_message().starts_with("Rector: "), "{}", gh.last_message());
        assert_eq!(p.unsent(&pc).1, 0);

        // The Mac gets all of it.
        m.sync(&gh, &mac, "Tech", true).unwrap();
        assert_eq!(read_here(&mac, "library/hymn-436.ewm").as_deref(), Some("Lift up your heads"));
        assert_eq!(gh.count(), 2, "nothing to send from the Mac");

        // Friday: a new item in the service. The plan and its text go up
        // together, as one commit.
        put_here(&pc, TEXT, "Blessed be God");
        put_here(&pc, PLAN, "[[cue]]\nfile = \"liturgies/opening-acclamation-2.ewm\"");
        assert_eq!(p.unsent(&pc).0.into_iter().collect::<Vec<_>>(), ["services/2026-11-22-1030"]);
        p.sync(&gh, &pc, "Rector", true).unwrap();
        assert_eq!(gh.count(), 3);
        assert_eq!(gh.last_message(), "Rector: services/2026-11-22-1030 (2 files)");
        assert!(p.unsent(&pc).0.is_empty(), "✓ sent");

        // The Mac cannot fetch the text: nothing of the commit is put in
        // place (no plan without its text), and it is tried again.
        let text_id = blob_sha(b"Blessed be God");
        gh.refuse.borrow_mut().insert(text_id);
        let e = m.sync(&gh, &mac, "Tech", true).unwrap_err();
        assert!(e.contains("nothing changed here"), "{e}");
        assert!(read_here(&mac, PLAN).is_none() && read_here(&mac, TEXT).is_none());
        assert!(
            std::fs::read_dir(local_path(&mac, "services/2026-11-22-1030/liturgies"))
                .map_or(true, |mut d| d.next().is_none()),
            "no partial files left"
        );
        gh.refuse.borrow_mut().clear();
        assert_eq!(m.sync(&gh, &mac, "Tech", true).unwrap().received, 2);
        assert_eq!(read_here(&mac, TEXT).as_deref(), Some("Blessed be God"));
        assert!(read_here(&mac, PLAN).is_some());

        // Removed on one computer: removed on the other.
        std::fs::remove_file(local_path(&pc, "parish.json")).unwrap();
        p.sync(&gh, &pc, "Rector", true).unwrap();
        assert!(gh.file("parish.json").is_none());
        m.sync(&gh, &mac, "Tech", true).unwrap();
        assert!(read_here(&mac, "parish.json").is_none());
        let _ = std::fs::remove_dir_all(pc);
        let _ = std::fs::remove_dir_all(mac);
    }

    #[test]
    fn a_save_still_being_written_waits_and_two_computers_take_turns() {
        let gh = Fake::default();
        gh.commit(&[("README.md", Some("x"))]);
        let (pc, mac) = (tmp("turns-pc"), tmp("turns-mac"));
        let (mut p, mut m) = (Mirror::new("r"), Mirror::new("r"));
        p.sync(&gh, &pc, "Rector", true).unwrap();
        m.sync(&gh, &mac, "Music", true).unwrap();

        // The text was saved long enough ago; the plan only just now: none
        // of the save goes until all of it is finished.
        put_here(&pc, TEXT, "Blessed be God");
        let plan = local_path(&pc, PLAN);
        std::fs::write(&plan, "[[cue]]").unwrap();
        assert_eq!(p.sync(&gh, &pc, "Rector", true).unwrap().sent, 0);
        assert!(gh.file(TEXT).is_none());
        // On quitting it goes anyway.
        assert_eq!(p.sync(&gh, &pc, "Rector", false).unwrap().sent, 2);

        // Both change different files at once: the second to send pulls
        // the first's commit, then sends its own on top.
        put_here(&pc, "library/hymn-1.ewm", "One");
        put_here(&mac, "library/anthem.ewm", "Anthem");
        p.sync(&gh, &pc, "Rector", true).unwrap();
        assert!(matches!(m.push(&gh, &mac, "Music", true, &mut Outcome::default()).unwrap(), Pushed::Behind));
        assert!(gh.file("library/anthem.ewm").is_none(), "never forced over the PC's commit");
        m.sync(&gh, &mac, "Music", true).unwrap();
        assert_eq!(gh.file("library/hymn-1.ewm").as_deref(), Some("One"));
        assert_eq!(gh.file("library/anthem.ewm").as_deref(), Some("Anthem"));
        assert_eq!(read_here(&mac, "library/hymn-1.ewm").as_deref(), Some("One"));
        p.sync(&gh, &pc, "Rector", true).unwrap();
        assert_eq!(read_here(&pc, "library/anthem.ewm").as_deref(), Some("Anthem"));

        // Both change the same file: theirs (first sent) is kept, ours is
        // put aside in .conflicts and named in the status.
        put_here(&pc, "library/hymn-1.ewm", "One (PC)");
        put_here(&mac, "library/hymn-1.ewm", "One (Mac)");
        p.sync(&gh, &pc, "Rector", true).unwrap();
        let o = m.sync(&gh, &mac, "Music", true).unwrap();
        assert_eq!(o.conflicts, 1);
        assert_eq!(read_here(&mac, "library/hymn-1.ewm").as_deref(), Some("One (PC)"));
        assert!(m.problems[0].contains("library/hymn-1.ewm"), "{:?}", m.problems);
        let aside: Vec<String> = walk(&mac.join(CONFLICTS_DIR)).into_keys().collect();
        assert!(aside.iter().any(|a| a.ends_with("library/hymn-1.ewm")), "{aside:?}");
        assert!(walk(&mac).keys().all(|k| !k.starts_with(".conflicts")), "never sent");
        let _ = std::fs::remove_dir_all(pc);
        let _ = std::fs::remove_dir_all(mac);
    }

    #[test]
    fn a_file_dated_in_the_future_does_not_hold_everything_back() {
        let gh = Fake::default();
        gh.commit(&[("README.md", Some("x"))]);
        let pc = tmp("future");
        let mut p = Mirror::new("r");
        p.sync(&gh, &pc, "Rector", true).unwrap();
        // Saved while this computer's clock was a day ahead.
        let odd = local_path(&pc, "library/hymn-9.ewm");
        std::fs::create_dir_all(odd.parent().unwrap()).unwrap();
        std::fs::write(&odd, "Nine").unwrap();
        std::fs::File::options()
            .write(true)
            .open(&odd)
            .unwrap()
            .set_modified(SystemTime::now() + Duration::from_secs(86_400))
            .unwrap();
        put_here(&pc, TEXT, "Blessed be God");
        assert_eq!(p.sync(&gh, &pc, "Rector", true).unwrap().sent, 2);
        assert_eq!(gh.file("library/hymn-9.ewm").as_deref(), Some("Nine"));
        assert_eq!(gh.file(TEXT).as_deref(), Some("Blessed be God"));
        assert_eq!(p.unsent(&pc).1, 0, "⇡ Not sent yet goes away");
        let _ = std::fs::remove_dir_all(pc);
    }

    #[test]
    fn open_marks_are_sent_now_and_then() {
        let gh = Fake::default();
        gh.commit(&[("README.md", Some("x"))]);
        let pc = tmp("marks");
        let mut p = Mirror::new("r");
        p.sync(&gh, &pc, "Rector", true).unwrap();
        put_here(&pc, "in-use/2026-11-22-1030.json", "{\"beat\":1}");
        p.sync(&gh, &pc, "Rector", true).unwrap();
        let after_open = gh.count();
        // The mark's 20-second confirmations are not each a commit.
        put_here(&pc, "in-use/2026-11-22-1030.json", "{\"beat\":2}");
        p.sync(&gh, &pc, "Rector", true).unwrap();
        assert_eq!(gh.count(), after_open);
        p.marks_at = 0;
        p.sync(&gh, &pc, "Rector", true).unwrap();
        assert_eq!(gh.count(), after_open + 1);
        // Closing the service removes the mark at once.
        std::fs::remove_file(local_path(&pc, "in-use/2026-11-22-1030.json")).unwrap();
        p.sync(&gh, &pc, "Rector", true).unwrap();
        assert!(gh.file("in-use/2026-11-22-1030.json").is_none());
        let _ = std::fs::remove_dir_all(pc);
    }
}

//! EpiscoPlanner became EpiscoBulletin. On a Mac an update replaces what is
//! inside the app but keeps its file name, so the first time the updated app
//! opens it renames itself, `EpiscoPlanner.app` to `EpiscoBulletin.app`, and
//! opens again from there (a running app must not go on under a path that is
//! gone). Whatever prevents it (no permission, a copy already there), the
//! app just carries on under the old file name.

use std::path::{Path, PathBuf};

const OLD: &str = "EpiscoPlanner.app";
const NEW: &str = "EpiscoBulletin.app";

/// Renames the app if it still has the old file name, and opens it again.
/// True: the renamed app is opening, and this one should quit.
pub fn to_new_name() -> bool {
    cfg!(target_os = "macos") && std::env::current_exe().is_ok_and(|exe| rename(&exe, open))
}

fn open(app: &Path) -> bool {
    // -n: a new copy, though this one is still running.
    std::process::Command::new("/usr/bin/open").arg("-n").arg(app).status().is_ok_and(|s| s.success())
}

/// `EpiscoPlanner.app/Contents/MacOS/<program>` → the app's folder.
fn old_app(exe: &Path) -> Option<PathBuf> {
    let app = exe.ancestors().nth(3)?;
    (app.file_name()? == OLD && exe.starts_with(app.join("Contents/MacOS"))).then(|| app.to_path_buf())
}

fn rename(exe: &Path, open: impl Fn(&Path) -> bool) -> bool {
    let Some(old) = old_app(exe) else { return false };
    let new = old.with_file_name(NEW);
    // Never over another copy.
    if new.symlink_metadata().is_ok() {
        return false;
    }
    if let Err(e) = std::fs::rename(&old, &new) {
        tracing::warn!("the app keeps its old file name: {e}");
        return false;
    }
    if open(&new) {
        return true;
    }
    // It didn't open: put the name back and carry on.
    if let Err(e) = std::fs::rename(&new, &old) {
        tracing::warn!("couldn't put the app's file name back: {e}");
    }
    false
}

#[cfg(test)]
mod tests {
    use super::*;

    fn app(test: &str, name: &str) -> (PathBuf, PathBuf) {
        let dir = std::env::temp_dir().join(format!("episco-rename-{test}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let exe = dir.join(name).join("Contents/MacOS/EpiscoBulletin");
        std::fs::create_dir_all(exe.parent().unwrap()).unwrap();
        std::fs::write(&exe, "program").unwrap();
        (dir, exe)
    }

    #[test]
    fn the_old_name_becomes_the_new_and_opens() {
        let (dir, exe) = app("new", OLD);
        assert!(rename(&exe, |p| p == dir.join(NEW) && p.join("Contents/MacOS/EpiscoBulletin").is_file()));
        assert!(!dir.join(OLD).exists());
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn a_copy_already_there_is_left_alone() {
        let (dir, exe) = app("both", OLD);
        std::fs::create_dir(dir.join(NEW)).unwrap();
        assert!(!rename(&exe, |_| panic!("nothing to open")));
        assert!(exe.is_file());
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn put_back_when_it_does_not_open() {
        let (dir, exe) = app("back", OLD);
        assert!(!rename(&exe, |_| false));
        assert!(exe.is_file() && !dir.join(NEW).exists());
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn any_other_name_is_kept() {
        let (dir, exe) = app("other", NEW);
        assert!(!rename(&exe, |_| panic!("nothing to open")));
        assert!(exe.is_file());
        std::fs::remove_dir_all(dir).unwrap();
        assert!(!rename(Path::new("/target/debug/EpiscoBulletin"), |_| panic!("nothing to open")));
    }
}

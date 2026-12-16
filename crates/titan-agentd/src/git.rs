//! The branch of a working folder, read from git's own `HEAD` file: no
//! process is run for it, since it is looked at on every poll.

use std::path::{Path, PathBuf};

/// Branch name, or the short commit of a detached `HEAD`.
pub fn branch(cwd: &str) -> Option<String> {
    let head = std::fs::read_to_string(git_dir(Path::new(cwd))?.join("HEAD")).ok()?;
    let head = head.trim();
    match head.strip_prefix("ref: ") {
        Some(name) => Some(name.strip_prefix("refs/heads/").unwrap_or(name).to_string()),
        None => head.get(..7).map(str::to_string),
    }
}

/// `.git` of the folder or of the first one above that has it; in a worktree
/// it is a file that says where the real one is.
fn git_dir(cwd: &Path) -> Option<PathBuf> {
    if !cwd.is_absolute() {
        return None;
    }
    let (folder, git) = cwd
        .ancestors()
        .map(|folder| (folder, folder.join(".git")))
        .find(|(_, git)| git.exists())?;
    if git.is_dir() {
        return Some(git);
    }
    let text = std::fs::read_to_string(&git).ok()?;
    Some(folder.join(text.trim().strip_prefix("gitdir: ")?))
}

#[cfg(test)]
mod tests {
    use super::branch;

    #[test]
    fn the_branch_of_a_folder_a_worktree_and_a_detached_head() {
        let root = std::env::temp_dir().join(format!("titan-agentd-git-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        let real = root.join("repo/.git/worktrees/w");
        std::fs::create_dir_all(&real).unwrap();
        std::fs::create_dir_all(root.join("repo/src")).unwrap();
        std::fs::create_dir_all(root.join("w")).unwrap();
        std::fs::write(root.join("repo/.git/HEAD"), "ref: refs/heads/feat/x\n").unwrap();
        std::fs::write(root.join("w/.git"), format!("gitdir: {}\n", real.display())).unwrap();
        std::fs::write(real.join("HEAD"), "0123456789abcdef\n").unwrap();
        let of = |path: &str| branch(root.join(path).to_str().unwrap());
        assert_eq!(of("repo/src").as_deref(), Some("feat/x"));
        assert_eq!(of("w").as_deref(), Some("0123456"));
        assert_eq!(branch(""), None);
        let _ = std::fs::remove_dir_all(&root);
    }
}

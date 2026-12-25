use anyhow::Context;
use std::cell::RefCell;
use std::ffi::{OsStr, OsString};
use std::io::{BufRead, BufReader, Read, Write};
use std::path::{Path, PathBuf};
use std::process::{Child, ChildStdin, ChildStdout, Command, Stdio};

pub enum Scope {
    Staged,
    Changed,
    Since(String),
}

pub fn changed_files(
    dir: &Path,
    scope: &Scope,
    pathspecs: &[PathBuf],
) -> anyhow::Result<Vec<PathBuf>> {
    // outside a repo, diff --cached only prints usage
    let toplevel = spawn(dir, &["rev-parse", "--show-toplevel"])?;

    let mut args: Vec<OsString> = vec![
        "diff".into(),
        "--name-only".into(),
        "-z".into(),
        "--relative".into(),
        "--diff-filter=ACMR".into(),
    ];
    match scope {
        Scope::Staged => args.push("--cached".into()),
        Scope::Changed => args.push("HEAD".into()),
        Scope::Since(r) => {
            args.push("--merge-base".into());
            args.push(OsString::from(r));
        }
    }
    args.push("--".into());
    args.extend(pathspecs.iter().map(|p| p.as_os_str().to_os_string()));

    let diff = spawn(dir, &args)?;
    finish(toplevel)?;
    let stdout = finish(diff)?;
    Ok(stdout
        .split(|&b| b == 0)
        .filter(|s| !s.is_empty())
        .map(|s| PathBuf::from(String::from_utf8_lossy(s).into_owned()))
        .collect())
}

// one `git cat-file` serves every staged file
pub struct StagedFiles<'a> {
    dir: &'a Path,
    batch: RefCell<Option<Batch>>,
}

struct Batch {
    requests: ChildStdin,
    replies: BufReader<ChildStdout>,
}

impl<'a> StagedFiles<'a> {
    pub fn new(dir: &'a Path) -> Self {
        StagedFiles {
            dir,
            batch: RefCell::new(None),
        }
    }

    pub fn read(&self, path: &Path) -> std::io::Result<Vec<u8>> {
        match self.read_batched(path) {
            Ok(Some(bytes)) => Ok(bytes),
            // `git show` words the error
            _ => staged_bytes(self.dir, path),
        }
    }

    fn read_batched(&self, path: &Path) -> std::io::Result<Option<Vec<u8>>> {
        let request = format!(":./{}", path.display());
        if request.contains('\n') {
            return Ok(None);
        }
        // an error drops the batch, never desynchronizes it
        let mut slot = self.batch.borrow_mut();
        let mut batch = match slot.take() {
            Some(batch) => batch,
            None => Batch::spawn(self.dir)?,
        };
        let blob = batch.blob(&request)?;
        *slot = Some(batch);
        Ok(blob)
    }
}

impl Batch {
    fn spawn(dir: &Path) -> std::io::Result<Batch> {
        let mut child = Command::new("git")
            .current_dir(dir)
            .args(["cat-file", "--batch"])
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .spawn()?;
        let pipes = child.stdin.take().zip(child.stdout.take());
        let (requests, replies) = pipes.ok_or(std::io::ErrorKind::BrokenPipe)?;
        Ok(Batch {
            requests,
            replies: BufReader::new(replies),
        })
    }

    fn blob(&mut self, request: &str) -> std::io::Result<Option<Vec<u8>>> {
        writeln!(self.requests, "{request}")?;
        let mut header = Vec::new();
        self.replies.read_until(b'\n', &mut header)?;
        let header = String::from_utf8_lossy(&header);
        let fields: Vec<&str> = header.trim_end().split(' ').collect();
        let [_, kind, size] = fields[..] else {
            return Ok(None);
        };
        let Ok(size) = size.parse::<usize>() else {
            return Ok(None);
        };
        let mut bytes = vec![0; size + 1];
        self.replies.read_exact(&mut bytes)?;
        bytes.pop();
        Ok((kind == "blob").then_some(bytes))
    }
}

pub fn staged_bytes(dir: &Path, path: &Path) -> std::io::Result<Vec<u8>> {
    let spec = format!(":./{}", path.display());
    let output = Command::new("git")
        .current_dir(dir)
        .args(["show", &spec])
        .output()
        .map_err(std::io::Error::other)?;
    if !output.status.success() {
        return Err(std::io::Error::other(
            String::from_utf8_lossy(&output.stderr).trim().to_string(),
        ));
    }
    Ok(output.stdout)
}

fn spawn(dir: &Path, args: &[impl AsRef<OsStr>]) -> anyhow::Result<Child> {
    Command::new("git")
        .current_dir(dir)
        .args(args)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .context("running git")
}

fn finish(child: Child) -> anyhow::Result<Vec<u8>> {
    let output = child.wait_with_output().context("running git")?;
    if !output.status.success() {
        anyhow::bail!("git: {}", String::from_utf8_lossy(&output.stderr).trim());
    }
    Ok(output.stdout)
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::TempDir;

    fn git(dir: &Path, args: &[&str]) {
        // global gpgsign or hooksPath would break tests
        let out = Command::new("git")
            .current_dir(dir)
            .env("GIT_CONFIG_GLOBAL", "/dev/null")
            .env("GIT_CONFIG_NOSYSTEM", "1")
            .args(args)
            .output()
            .expect("spawn git");
        assert!(
            out.status.success(),
            "git {args:?} failed: {}",
            String::from_utf8_lossy(&out.stderr)
        );
    }

    fn commit(dir: &Path, msg: &str) {
        git(
            dir,
            &[
                "-c",
                "user.name=t",
                "-c",
                "user.email=t@t",
                "commit",
                "-qm",
                msg,
            ],
        );
    }

    fn init_repo() -> TempDir {
        let dir = tempfile::tempdir().unwrap();
        git(dir.path(), &["init", "-q", "-b", "main"]);
        dir
    }

    #[test]
    fn batched_reads_agree_with_git_show() {
        let repo = init_repo();
        let dir = repo.path();
        std::fs::create_dir(dir.join("sub")).unwrap();
        let names = ["a b.md", "empty.md", "é.md", "sub/blob 3.md", "nul.md"];
        for (name, body) in names
            .iter()
            .zip(["one\n", "", "no newline", "x\ny\n", "\0\n\0"])
        {
            std::fs::write(dir.join(name), body).unwrap();
        }
        git(dir, &["add", "-A"]);
        std::fs::write(dir.join("a b.md"), "changed\n").unwrap();
        let staged = StagedFiles::new(dir);
        for name in names
            .iter()
            .chain(&["missing.md", "sub", "a b.md", "two\nlines.md", "é.md"])
        {
            let path = Path::new(name);
            let show = |r: std::io::Result<Vec<u8>>| r.map_err(|e| e.to_string());
            assert_eq!(
                show(staged.read(path)),
                show(staged_bytes(dir, path)),
                "{name}"
            );
        }
        let nested = dir.join("sub");
        let staged = StagedFiles::new(&nested);
        assert_eq!(staged.read(Path::new("blob 3.md")).unwrap(), b"x\ny\n");
    }

    #[test]
    fn staged_reads_index_not_working_tree() {
        let repo = init_repo();
        let dir = repo.path();
        std::fs::write(dir.join("a b.md"), "old\n").unwrap();
        git(dir, &["add", "."]);
        commit(dir, "base");

        std::fs::write(dir.join("a b.md"), "staged\n").unwrap();
        git(dir, &["add", "."]);
        std::fs::write(dir.join("a b.md"), "working\n").unwrap();

        let files = changed_files(dir, &Scope::Staged, &[PathBuf::from(".")]).unwrap();
        assert_eq!(files, vec![PathBuf::from("a b.md")]);

        let source = staged_bytes(dir, Path::new("a b.md")).unwrap();
        assert_eq!(source, b"staged\n");
    }

    #[test]
    fn rename_yields_new_path_and_deletion_is_dropped() {
        let repo = init_repo();
        let dir = repo.path();
        std::fs::write(dir.join("a.md"), "content\n").unwrap();
        std::fs::write(dir.join("c.md"), "bye\n").unwrap();
        git(dir, &["add", "."]);
        commit(dir, "base");

        git(dir, &["mv", "a.md", "b.md"]);
        git(dir, &["rm", "-q", "c.md"]);

        let files = changed_files(dir, &Scope::Staged, &[PathBuf::from(".")]).unwrap();
        assert_eq!(files, vec![PathBuf::from("b.md")]);
    }

    #[test]
    fn changed_covers_staged_and_unstaged() {
        let repo = init_repo();
        let dir = repo.path();
        std::fs::write(dir.join("a.md"), "a\n").unwrap();
        std::fs::write(dir.join("b.md"), "b\n").unwrap();
        git(dir, &["add", "."]);
        commit(dir, "base");

        std::fs::write(dir.join("a.md"), "a changed staged\n").unwrap();
        git(dir, &["add", "a.md"]);
        std::fs::write(dir.join("b.md"), "b changed unstaged\n").unwrap();

        let mut files = changed_files(dir, &Scope::Changed, &[PathBuf::from(".")]).unwrap();
        files.sort();
        assert_eq!(files, vec![PathBuf::from("a.md"), PathBuf::from("b.md")]);
    }

    #[test]
    fn since_uses_merge_base_not_tip() {
        let repo = init_repo();
        let dir = repo.path();
        std::fs::write(dir.join("b.md"), "b\n").unwrap();
        std::fs::write(dir.join("c.md"), "c\n").unwrap();
        git(dir, &["add", "."]);
        commit(dir, "base");

        git(dir, &["checkout", "-qb", "topic"]);
        std::fs::write(dir.join("b.md"), "b on topic\n").unwrap();
        git(dir, &["add", "."]);
        commit(dir, "topic changes b");

        git(dir, &["checkout", "-q", "main"]);
        std::fs::write(dir.join("c.md"), "c on main\n").unwrap();
        git(dir, &["add", "."]);
        commit(dir, "main advances");

        git(dir, &["checkout", "-q", "topic"]);

        let files = changed_files(
            dir,
            &Scope::Since("main".to_string()),
            &[PathBuf::from(".")],
        )
        .unwrap();
        assert_eq!(files, vec![PathBuf::from("b.md")]);
    }

    #[test]
    fn paths_are_relative_to_dir_and_outside_dir_is_excluded() {
        let repo = init_repo();
        let dir = repo.path();
        std::fs::create_dir(dir.join("sub")).unwrap();
        std::fs::write(dir.join("sub/x.md"), "x\n").unwrap();
        std::fs::write(dir.join("top.md"), "top\n").unwrap();
        git(dir, &["add", "."]);

        let files = changed_files(&dir.join("sub"), &Scope::Staged, &[PathBuf::from(".")]).unwrap();
        assert_eq!(files, vec![PathBuf::from("x.md")]);

        let narrowed = changed_files(dir, &Scope::Staged, &[PathBuf::from("sub")]).unwrap();
        assert_eq!(narrowed, vec![PathBuf::from("sub/x.md")]);
    }

    #[test]
    fn staged_bytes_of_a_path_not_in_the_index_is_an_error() {
        let repo = init_repo();
        assert!(staged_bytes(repo.path(), Path::new("missing.md")).is_err());
    }

    #[test]
    fn since_with_an_unknown_ref_is_a_clear_error() {
        let repo = init_repo();
        let err = changed_files(
            repo.path(),
            &Scope::Since("nope".to_string()),
            &[PathBuf::from(".")],
        )
        .unwrap_err();
        assert!(err.to_string().contains("bad revision"), "{err}");
    }

    #[test]
    fn outside_a_repo_is_a_clear_error() {
        let dir = tempfile::tempdir().unwrap();
        let err = changed_files(dir.path(), &Scope::Staged, &[PathBuf::from(".")]).unwrap_err();
        assert!(err.to_string().contains("git repository"));
    }

    #[test]
    fn empty_selection_is_ok() {
        let repo = init_repo();
        let dir = repo.path();
        std::fs::write(dir.join("a.md"), "a\n").unwrap();
        git(dir, &["add", "."]);
        commit(dir, "base");

        let files = changed_files(dir, &Scope::Staged, &[PathBuf::from(".")]).unwrap();
        assert_eq!(files, Vec::<PathBuf>::new());
    }
}

use crate::app_event::AppEvent;
use crate::app_event_sender::AppEventSender;
use crate::app_server_session::AppServerSession;
use crate::app_server_session::ThreadParamsMode;
use crate::app_server_session::fs::resolve_preview_path;
use crate::markdown_render::FileLink;
use crate::markdown_render::is_markdown_file;
use codex_app_server_client::AppServerPath;
use codex_protocol::ThreadId;
use codex_utils_path_uri::PathUri;
use color_eyre::eyre::Result;
use color_eyre::eyre::ensure;
use std::path::Path;
use std::path::PathBuf;
use std::process::Stdio;
use std::time::Duration;

fn launcher(path: &Path) -> bool {
    const LAUNCHERS: &[&str] = &[
        "action", "app", "command", "dmg", "fileloc", "inetloc", "mpkg", "pkg", "scpt", "scptd",
        "terminal", "tool", "url", "webloc", "workflow",
    ];
    path.extension()
        .and_then(|ext| ext.to_str())
        .is_some_and(|ext| LAUNCHERS.iter().any(|ty| ext.eq_ignore_ascii_case(ty)))
}

fn eligible(mode: ThreadParamsMode, link: &FileLink) -> bool {
    mode == ThreadParamsMode::Embedded && (link.location.is_none() || is_markdown_file(&link.path))
}

async fn local_document(cwd: &PathUri, path: &str) -> Result<PathBuf> {
    let resolved =
        resolve_preview_path(&AppServerPath::from_app_server(path), cwd)?.to_abs_path()?;
    let cwd = cwd.to_abs_path()?;
    let root = tokio::fs::canonicalize(cwd.as_path()).await?;
    let file = tokio::fs::canonicalize(resolved.as_path()).await?;
    if !file.starts_with(&root) {
        ensure!(
            Path::new(path).is_absolute()
                && !resolved.as_path().starts_with(cwd.as_path())
                && !tokio::fs::symlink_metadata(resolved.as_path())
                    .await?
                    .is_symlink(),
            "the link points outside this workspace"
        );
    }
    let metadata = tokio::fs::metadata(&file).await?;
    ensure!(metadata.is_file(), "not a regular file");
    ensure!(
        !launcher(&file) && !launcher(resolved.as_path()),
        "this file can launch a program"
    );
    #[cfg(unix)]
    ensure!(
        std::os::unix::fs::PermissionsExt::mode(&metadata.permissions()) & 0o111 == 0,
        "this file is executable"
    );
    Ok(file)
}

pub(super) async fn try_open(
    server: &AppServerSession,
    source: ThreadId,
    link: &FileLink,
    events: &AppEventSender,
) -> bool {
    if !cfg!(target_os = "macos")
        || !crate::conversation::enabled()
        || !eligible(server.thread_params_mode(), link)
    {
        return false;
    }
    let open = async {
        let cwd = server.file_system().preview_workspace(source).await?;
        let file = local_document(&cwd, &link.path).await?;
        let status = tokio::process::Command::new("/usr/bin/open")
            .arg(file)
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .kill_on_drop(true)
            .status()
            .await?;
        ensure!(
            status.success(),
            "macOS could not open this file with its default app"
        );
        Ok::<(), color_eyre::Report>(())
    };
    let reason = match tokio::time::timeout(Duration::from_secs(2), open).await {
        Ok(Ok(())) => return true,
        Ok(Err(err)) => err.to_string(),
        Err(_) => "the request timed out".to_string(),
    };
    events.send(AppEvent::InsertHistoryCell(Box::new(
        crate::history_cell::new_info_event(
            format!("Using the Sidecar preview because {reason}."),
            None,
        ),
    )));
    false
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::markdown_render::SourceLocation;

    #[test]
    fn local_markdown_opens_externally_even_with_a_line_anchor() {
        let mut link = FileLink {
            path: "notes.md".into(),
            location: Some(SourceLocation::single(12, None)),
        };
        assert!(eligible(ThreadParamsMode::Embedded, &link));
        assert!(!eligible(ThreadParamsMode::Remote, &link));
        assert!(!eligible(ThreadParamsMode::Cloud, &link));
        link.path = "src/lib.rs".into();
        assert!(!eligible(ThreadParamsMode::Embedded, &link));
        link.location = None;
        assert!(eligible(ThreadParamsMode::Embedded, &link));
    }

    #[cfg(unix)]
    #[tokio::test]
    async fn local_documents_include_unlisted_types_and_explicit_absolute_paths() -> Result<()> {
        let dir = tempfile::tempdir()?;
        let root = dir.path().join("project");
        std::fs::create_dir(&root)?;
        let cwd = PathUri::from_host_native_path(&root)?;
        for name in ["Makefile", "Final draft.PDF", "notes.md", "data.parquet"] {
            let file = root.join(name);
            std::fs::write(&file, "")?;
            assert_eq!(local_document(&cwd, name).await?, file.canonicalize()?);
        }
        let outside = dir.path().join("report.md");
        std::fs::write(&outside, "")?;
        assert_eq!(
            local_document(&cwd, outside.to_str().unwrap()).await?,
            outside.canonicalize()?
        );
        Ok(())
    }

    #[cfg(unix)]
    #[tokio::test]
    async fn launchers_and_escaping_symlinks_stay_in_sidecar() -> Result<()> {
        use std::fs;
        use std::os::unix::fs::PermissionsExt;
        use std::os::unix::fs::symlink;

        let dir = tempfile::tempdir()?;
        let root = dir.path().join("project");
        fs::create_dir(&root)?;
        let cwd = PathUri::from_host_native_path(&root)?;
        let pdf = root.join("Final draft.PDF");
        fs::write(&pdf, "")?;
        fs::create_dir(root.join("folder.md"))?;
        fs::write(dir.path().join("outside.md"), "")?;
        symlink("../outside.md", root.join("escape.md"))?;
        fs::write(root.join("script.command"), "")?;
        symlink("script.command", root.join("alias.md"))?;
        fs::set_permissions(&pdf, fs::Permissions::from_mode(0o755))?;
        for path in [
            "missing.md",
            "folder.md",
            "../outside.md",
            "escape.md",
            "script.command",
            "alias.md",
            "Final draft.PDF",
        ] {
            assert!(local_document(&cwd, path).await.is_err(), "{path}");
        }
        Ok(())
    }
}

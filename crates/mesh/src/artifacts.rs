//! Bounded, operator-published artifact reads.
//!
//! Names resolve only beneath an explicitly configured, privately owned
//! directory. Every lookup uses `openat`/`O_NOFOLLOW` relative to a directory
//! descriptor, so a symlink swap cannot redirect the read outside that root.

use anyhow::{Context, Result, ensure};
use base64::Engine as _;
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::ffi::CString;
use std::io::Read;
use std::path::Component;
use std::path::Path;

const MAX_ARTIFACT_BYTES: usize = 128 * 1024;
const MAX_ROOT_PATH_BYTES: usize = 4096;

/// Return one explicitly published artifact as verified metadata and base64.
///
/// `root` must be an absolute, real directory owned by the calling user with
/// no group/other permissions. `name` is one non-hidden basename. Only regular
/// files owned by the caller and with no group/other permissions can be read.
/// The open file descriptor remains anchored to the root lookup and the reader
/// consumes at most `MAX_ARTIFACT_BYTES + 1`, detecting concurrent file growth.
pub fn read(root: &Path, name: &str) -> Result<Value> {
    validate_name(name)?;
    #[cfg(unix)]
    {
        read_unix(root, name)
    }
    #[cfg(not(unix))]
    {
        let _ = root;
        bail!("operator artifacts require descriptor-relative no-follow filesystem support")
    }
}

fn validate_name(name: &str) -> Result<()> {
    ensure!(!name.is_empty(), "artifact name is empty");
    ensure!(name.len() <= 255, "artifact name exceeds 255 bytes");
    ensure!(
        !name.starts_with('.'),
        "hidden artifact names are not allowed"
    );
    ensure!(
        !name.contains('/') && !name.contains('\\'),
        "artifact name must be a single basename"
    );
    ensure!(
        !name.chars().any(char::is_control),
        "artifact name contains a control character"
    );
    ensure!(name != "." && name != "..", "invalid artifact basename");
    Ok(())
}

#[cfg(unix)]
fn read_unix(root: &Path, name: &str) -> Result<Value> {
    use std::os::fd::{AsRawFd, FromRawFd, OwnedFd};

    ensure!(
        root.is_absolute(),
        "artifact export root must be an absolute path"
    );
    // Resolve each component relative to an already-open directory. Applying
    // O_NOFOLLOW only to the final root pathname would still permit an
    // intermediate symlink in one of the parent components.
    let mut components = root.components().peekable();
    ensure!(
        matches!(components.next(), Some(Component::RootDir)),
        "artifact export root must be absolute"
    );
    let slash = CString::new("/").expect("static slash contains no NUL");
    let raw_root = unsafe {
        libc::open(
            slash.as_ptr(),
            libc::O_RDONLY | libc::O_CLOEXEC | libc::O_DIRECTORY | libc::O_NOFOLLOW,
        )
    };
    if raw_root < 0 {
        return Err(std::io::Error::last_os_error()).context("open filesystem root safely");
    }
    let mut root_fd = unsafe { OwnedFd::from_raw_fd(raw_root) };
    let mut root_bytes = 1usize;
    for component in components {
        let Component::Normal(component) = component else {
            anyhow::bail!("artifact export root must be a normalized absolute path");
        };
        root_bytes = root_bytes.saturating_add(component.as_encoded_bytes().len() + 1);
        ensure!(
            root_bytes <= MAX_ROOT_PATH_BYTES,
            "artifact export root path has invalid length"
        );
        let component = CString::new(component.as_encoded_bytes())
            .context("artifact export root contains NUL")?;
        let descriptor = unsafe {
            libc::openat(
                root_fd.as_raw_fd(),
                component.as_ptr(),
                libc::O_RDONLY | libc::O_CLOEXEC | libc::O_DIRECTORY | libc::O_NOFOLLOW,
            )
        };
        if descriptor < 0 {
            return Err(std::io::Error::last_os_error())
                .context("open artifact export root component without following symlinks");
        }
        root_fd = unsafe { OwnedFd::from_raw_fd(descriptor) };
    }
    let root_stat = fstat(root_fd.as_raw_fd()).context("inspect artifact export root")?;
    let uid = effective_uid();
    ensure!(
        root_stat.st_uid == uid,
        "artifact export root must be owned by the service user"
    );
    ensure!(
        root_stat.st_mode & libc::S_IFMT == libc::S_IFDIR,
        "artifact export root is not a directory"
    );
    ensure!(
        root_stat.st_mode & 0o077 == 0,
        "artifact export root must not be accessible to group/other users"
    );

    let name_cstr = CString::new(name).context("artifact name contains NUL")?;
    let raw_file = unsafe {
        libc::openat(
            root_fd.as_raw_fd(),
            name_cstr.as_ptr(),
            libc::O_RDONLY | libc::O_CLOEXEC | libc::O_NOFOLLOW | libc::O_NONBLOCK,
        )
    };
    if raw_file < 0 {
        return Err(std::io::Error::last_os_error())
            .context("open published artifact beneath configured root");
    }
    let file_fd = unsafe { OwnedFd::from_raw_fd(raw_file) };
    let file_stat = fstat(file_fd.as_raw_fd()).context("inspect published artifact")?;
    ensure!(
        file_stat.st_mode & libc::S_IFMT == libc::S_IFREG,
        "published artifact must be a regular file"
    );
    ensure!(
        file_stat.st_uid == uid,
        "published artifact must be owned by the service user"
    );
    ensure!(
        file_stat.st_mode & 0o077 == 0,
        "published artifact must not be accessible to group/other users"
    );
    ensure!(
        file_stat.st_size >= 0 && file_stat.st_size as u64 <= MAX_ARTIFACT_BYTES as u64,
        "published artifact exceeds 128 KiB"
    );

    // SAFETY: File::from(OwnedFd) takes exclusive ownership of this already
    // validated file descriptor. Its inode remains stable if the path changes.
    let file = std::fs::File::from(file_fd);
    let mut bytes = Vec::with_capacity(file_stat.st_size as usize);
    file.take((MAX_ARTIFACT_BYTES + 1) as u64)
        .read_to_end(&mut bytes)
        .context("read published artifact")?;
    ensure!(
        bytes.len() <= MAX_ARTIFACT_BYTES,
        "published artifact grew beyond 128 KiB while being read"
    );
    let sha256 = format!("{:x}", Sha256::digest(&bytes));
    Ok(json!({
        "name": name,
        "sha256": sha256,
        "size_bytes": bytes.len(),
        "data_base64": base64::engine::general_purpose::STANDARD.encode(bytes),
    }))
}

#[cfg(unix)]
fn effective_uid() -> libc::uid_t {
    unsafe { libc::geteuid() }
}

#[cfg(unix)]
fn fstat(fd: std::os::fd::RawFd) -> std::io::Result<libc::stat> {
    // SAFETY: `stat` is a plain C output struct, and `fd` is owned/alive for
    // the duration of this syscall.
    let mut stat = unsafe { std::mem::zeroed::<libc::stat>() };
    let result = unsafe { libc::fstat(fd, &mut stat) };
    if result < 0 {
        Err(std::io::Error::last_os_error())
    } else {
        Ok(stat)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::os::unix::fs::{OpenOptionsExt, PermissionsExt};

    struct Scratch(PathBuf);

    use std::path::PathBuf;

    impl Scratch {
        fn new() -> Self {
            let path =
                std::env::temp_dir().join(format!("codex-mesh-artifacts-{}", uuid::Uuid::new_v4()));
            std::fs::create_dir(&path).unwrap();
            std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o700)).unwrap();
            Self(path)
        }

        fn put(&self, name: &str, bytes: &[u8], mode: u32) {
            let path = self.0.join(name);
            std::fs::write(&path, bytes).unwrap();
            std::fs::set_permissions(path, std::fs::Permissions::from_mode(mode)).unwrap();
        }
    }

    impl Drop for Scratch {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }

    #[test]
    fn reads_regular_private_file_with_digest_and_base64() {
        let scratch = Scratch::new();
        let bytes = b"mesh artifact fixture\0\xff\n";
        scratch.put("result.bin", bytes, 0o600);
        let result = read(&scratch.0, "result.bin").unwrap();
        assert_eq!(result["name"], "result.bin");
        assert_eq!(result["size_bytes"], bytes.len());
        assert_eq!(result["sha256"], format!("{:x}", Sha256::digest(bytes)));
        assert_eq!(
            base64::engine::general_purpose::STANDARD
                .decode(result["data_base64"].as_str().unwrap())
                .unwrap(),
            bytes
        );
    }

    #[test]
    fn rejects_dot_paths_separators_controls_and_overlong_names() {
        let scratch = Scratch::new();
        for name in [
            "",
            ".hidden",
            "..",
            "../secret",
            "sub/file",
            r"sub\file",
            "bad\nname",
            "bad\u{007f}name",
            &"a".repeat(256),
        ] {
            assert!(
                read(&scratch.0, name).is_err(),
                "accepted unsafe name {name:?}"
            );
        }
    }

    #[test]
    fn refuses_symlinks_in_root_and_file() {
        let scratch = Scratch::new();
        let outside = Scratch::new();
        outside.put("secret", b"not publishable", 0o600);
        std::os::unix::fs::symlink(outside.0.join("secret"), scratch.0.join("link")).unwrap();
        assert!(read(&scratch.0, "link").is_err());
        let root_link = scratch.0.with_extension("root-link");
        std::os::unix::fs::symlink(&scratch.0, &root_link).unwrap();
        assert!(read(&root_link, "link").is_err());
        std::fs::remove_file(root_link).unwrap();
    }

    #[test]
    fn refuses_symlinks_in_intermediate_root_components() {
        let scratch = Scratch::new();
        let actual = scratch.0.join("actual");
        std::fs::create_dir(&actual).unwrap();
        std::fs::set_permissions(&actual, std::fs::Permissions::from_mode(0o700)).unwrap();
        std::fs::write(actual.join("result"), b"private").unwrap();
        std::fs::set_permissions(
            actual.join("result"),
            std::fs::Permissions::from_mode(0o600),
        )
        .unwrap();
        let link = scratch.0.join("linked");
        std::os::unix::fs::symlink(&actual, &link).unwrap();
        assert!(read(&link.join("."), "result").is_err());
        let path_with_parent_link = link.join("child");
        assert!(read(&path_with_parent_link, "result").is_err());
    }

    #[test]
    fn refuses_non_regular_files_and_unprivate_files() {
        let scratch = Scratch::new();
        std::os::unix::net::UnixListener::bind(scratch.0.join("socket")).unwrap();
        assert!(read(&scratch.0, "socket").is_err());
        scratch.put("public", b"must not disclose", 0o644);
        assert!(read(&scratch.0, "public").is_err());
        scratch.put("valid", b"ok", 0o600);
        std::fs::set_permissions(&scratch.0, std::fs::Permissions::from_mode(0o755)).unwrap();
        assert!(read(&scratch.0, "valid").is_err());
    }

    #[test]
    fn refuses_nonexistent_and_oversized_files() {
        let scratch = Scratch::new();
        assert!(read(&scratch.0, "missing").is_err());
        let oversized = vec![b'x'; MAX_ARTIFACT_BYTES + 1];
        scratch.put("too-large", &oversized, 0o600);
        assert!(read(&scratch.0, "too-large").is_err());
    }

    #[test]
    fn directory_descriptor_prevents_root_path_replacement() {
        use std::os::fd::{AsRawFd, FromRawFd, OwnedFd};

        let scratch = Scratch::new();
        scratch.put("kept", b"inside root", 0o600);
        let opened = std::fs::OpenOptions::new()
            .read(true)
            .custom_flags(libc::O_DIRECTORY | libc::O_NOFOLLOW)
            .open(&scratch.0)
            .unwrap();
        let anchored_path = scratch.0.with_extension("moved");
        std::fs::rename(&scratch.0, &anchored_path).unwrap();
        std::fs::create_dir(&scratch.0).unwrap();
        std::fs::set_permissions(&scratch.0, std::fs::Permissions::from_mode(0o700)).unwrap();
        std::fs::write(scratch.0.join("kept"), b"outside root replacement").unwrap();
        let fd = opened.as_raw_fd();
        let name = CString::new("kept").unwrap();
        let raw = unsafe {
            libc::openat(
                fd,
                name.as_ptr(),
                libc::O_RDONLY | libc::O_CLOEXEC | libc::O_NOFOLLOW | libc::O_NONBLOCK,
            )
        };
        assert!(raw >= 0);
        let anchored_file = unsafe { OwnedFd::from_raw_fd(raw) };
        let mut contents = Vec::new();
        std::fs::File::from(anchored_file)
            .read_to_end(&mut contents)
            .unwrap();
        assert_eq!(contents, b"inside root");
        std::fs::remove_dir_all(&scratch.0).unwrap();
        std::fs::rename(anchored_path, &scratch.0).unwrap();
    }
}

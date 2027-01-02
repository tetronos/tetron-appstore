//! Puts `~/.local/bin` on the PATH of the user's own shell after the first
//! install (ASSTO-004). Pure string generation: the shell line runs at the end
//! of an install, in the same terminal, so the user sees what it did.

use crate::USER_BIN_ADDED;

/// Shipped by the Debian package: login shells get the folders from it.
const PROFILE_D: &str = "/etc/profile.d/tetron-apps-path.sh";

/// Set to anything to keep the Store from changing shell files.
pub const NO_PATH: &str = "TETRON_APPSTORE_NO_PATH";

/// The file of the user's shell, relative to the home folder (`$ZDOTDIR` for
/// zsh), and the line for it. The line adds the folder at the end, and only
/// when it is not there.
fn target(shell: &str, macos: bool) -> (&'static str, &'static str) {
    const SH: &str = r#"case ":$PATH:" in *":$HOME/.local/bin:"*) ;; *) export PATH="$PATH:$HOME/.local/bin" ;; esac # added by tetron-appstore"#;
    match shell.rsplit('/').next().unwrap_or("") {
        "zsh" => ("${ZDOTDIR:-$HOME}/.zshrc", SH),
        // Terminal on macOS starts login shells, which do not read .bashrc.
        "bash" if macos => ("$HOME/.bash_profile", SH),
        "bash" => ("$HOME/.bashrc", SH),
        "fish" => ("${XDG_CONFIG_HOME:-$HOME/.config}/fish/config.fish", "fish_add_path --append --path $HOME/.local/bin # added by tetron-appstore"),
        _ => ("$HOME/.profile", SH),
    }
}

/// The shell command that lets the user's shell find `what`. Empty when it
/// does already. It changes a plain file the user can write, once; for a link
/// or a read-only file (managed dotfiles, NixOS), or with [`NO_PATH`], it
/// prints the line instead.
pub fn setup(what: &str) -> String {
    if std::env::var_os(USER_BIN_ADDED).is_none() {
        return String::new();
    }
    setup_for(what, &std::env::var("SHELL").unwrap_or_default(), cfg!(target_os = "macos"), PROFILE_D)
}

fn setup_for(what: &str, shell: &str, macos: bool, profile_d: &str) -> String {
    let (file, line) = target(shell, macos);
    // zsh and fish do not read /etc/profile.d.
    let login = if matches!(shell.rsplit('/').next(), Some("zsh" | "fish")) { "false".to_string() } else { format!("[ -r {profile_d} ]") };
    format!(
        "_f=\"{file}\"; \
if {login}; then echo 'To start {what} from your own shell too, log out and in again.'; \
elif [ -f \"$_f\" ] && grep -v '^[[:space:]]*#' \"$_f\" | grep -q '[.]local/bin'; then echo 'To start {what} from your own shell too, open a new terminal.'; \
elif [ -z \"${{{NO_PATH}:-}}\" ] && [ ! -L \"$_f\" ] && {{ [ ! -e \"$_f\" ] || {{ [ -f \"$_f\" ] && [ -w \"$_f\" ]; }}; }} \
&& mkdir -p \"$(dirname \"$_f\")\" 2>/dev/null && printf '\\n%s\\n' '{line}' 2>/dev/null >> \"$_f\"; \
then echo \"Added ~/.local/bin to the PATH in $_f. To start {what} from your own shell too, open a new terminal.\"; \
else echo \"To start {what} from your own shell too, add this line to $_f:\"; echo '  {line}'; fi; "
    )
}

#[cfg(all(test, unix))]
mod tests {
    use super::*;
    use std::os::unix::fs::{symlink, PermissionsExt};
    use std::path::{Path, PathBuf};
    use std::process::Command;

    struct Home(PathBuf);
    impl Home {
        fn new(n: &str) -> Home {
            let p = std::env::temp_dir().join(format!("tetron-shellpath-{n}-{}", std::process::id()));
            std::fs::create_dir_all(&p).unwrap();
            Home(p)
        }
        fn run(&self, shell: &str, macos: bool, profile_d: &str, env: &[(&str, &str)]) -> String {
            let c = setup_for("demo", shell, macos, profile_d);
            let o = Command::new("sh").args(["-c", &c]).env_clear().env("PATH", "/usr/bin:/bin").env("HOME", &self.0).envs(env.iter().copied()).output().unwrap();
            assert!(o.status.success() && o.stderr.is_empty(), "{c}\n{o:?}");
            String::from_utf8(o.stdout).unwrap()
        }
        fn read(&self, f: &str) -> String {
            std::fs::read_to_string(self.0.join(f)).unwrap_or_default()
        }
    }
    impl Drop for Home {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }

    const NONE: &str = "/nonexistent";

    #[test]
    fn each_shell_gets_its_file_once() {
        for (shell, macos, file) in [
            ("/bin/bash", false, ".bashrc"),
            ("/bin/bash", true, ".bash_profile"),
            ("/usr/bin/zsh", false, ".zshrc"),
            ("/usr/bin/fish", false, ".config/fish/config.fish"),
            ("", false, ".profile"),
        ] {
            let h = Home::new(&file.replace('/', "-"));
            assert!(h.run(shell, macos, NONE, &[]).starts_with("Added ~/.local/bin"), "{file}");
            let first = h.read(file);
            assert!(first.contains(".local/bin"), "{file}: {first}");
            assert!(h.run(shell, macos, NONE, &[]).contains("open a new terminal"));
            assert_eq!(h.read(file), first, "{file}: only once");
        }
    }

    /// The file keeps its text, also without a newline at its end, and the
    /// line works: the folder comes last and not twice.
    #[test]
    fn the_line_appends_the_folder() {
        let h = Home::new("line");
        std::fs::write(h.0.join(".bashrc"), "# ~/.local/bin in a comment\nA=1").unwrap();
        h.run("/bin/bash", false, NONE, &[]);
        let o = Command::new("sh").args(["-c", ". \"$HOME/.bashrc\"; . \"$HOME/.bashrc\"; echo \"$A $PATH\""]).env_clear().env("PATH", "/usr/bin:/bin").env("HOME", &h.0).output().unwrap();
        assert_eq!(String::from_utf8_lossy(&o.stdout).trim(), format!("1 /usr/bin:/bin:{}/.local/bin", h.0.display()));
    }

    #[test]
    fn managed_files_and_the_switch_only_print() {
        let h = Home::new("managed");
        let prints = |env: &[(&str, &str)]| h.run("/bin/bash", false, NONE, env).contains("add this line to");
        assert!(prints(&[(NO_PATH, "1")]) && h.read(".bashrc").is_empty(), "switched off");
        std::fs::write(h.0.join("real"), "A=1\n").unwrap();
        symlink(h.0.join("real"), h.0.join(".bashrc")).unwrap();
        assert!(prints(&[]) && h.read("real") == "A=1\n", "a link");
        std::fs::remove_file(h.0.join(".bashrc")).unwrap();
        std::fs::write(h.0.join(".bashrc"), "A=1\n").unwrap();
        std::fs::set_permissions(h.0.join(".bashrc"), std::fs::Permissions::from_mode(0o444)).unwrap();
        // Root can write a read-only file.
        if !Command::new("test").arg("-w").arg(h.0.join(".bashrc")).status().unwrap().success() {
            assert!(prints(&[]) && h.read(".bashrc") == "A=1\n", "read-only");
        }
    }

    /// With the package's file, login shells have the folders: nothing is changed.
    #[test]
    fn the_packages_file_is_enough_for_bash_not_zsh() {
        let here = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../packaging/tetron-apps-path.sh");
        let here = here.to_str().unwrap();
        let h = Home::new("package");
        assert!(h.run("/bin/bash", false, here, &[]).contains("log out and in again") && h.read(".bashrc").is_empty());
        assert!(h.run("/bin/zsh", false, here, &[]).starts_with("Added"));
        std::fs::create_dir_all(h.0.join("go/bin")).unwrap();
        let o = Command::new("sh").args(["-eu", "-c", ". \"$0\"; . \"$0\"; echo \"$PATH\"", here]).env_clear().env("PATH", "/usr/bin:/bin").env("HOME", &h.0).output().unwrap();
        let d = h.0.display();
        let out = String::from_utf8_lossy(&o.stdout).trim().replace(":/home/linuxbrew/.linuxbrew/bin", "");
        assert_eq!(out, format!("/usr/bin:/bin:{d}/.local/bin:{d}/go/bin"));
    }
}

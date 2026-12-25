use std::env;
use std::ffi::{OsStr, OsString};
use std::fs;
use std::io::{self, IsTerminal, Read, Write};
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::thread;
use std::time::Duration;

const XBPS_INSTALL: &str = "xbps-install";
const XBPS_REMOVE: &str = "xbps-remove";
const XBPS_QUERY: &str = "xbps-query";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Lang {
    En,
    Es,
}

impl Lang {
    fn from_code(code: &str) -> Option<Self> {
        let trimmed = code.trim().to_ascii_lowercase();
        if trimmed == "en" || trimmed.starts_with("en_") || trimmed.starts_with("en-") {
            Some(Lang::En)
        } else if trimmed == "es" || trimmed.starts_with("es_") || trimmed.starts_with("es-") {
            Some(Lang::Es)
        } else {
            None
        }
    }

    fn detect_from(
        vpak_lang: Option<&str>,
        lc_all: Option<&str>,
        lc_messages: Option<&str>,
        language: Option<&str>,
        lang: Option<&str>,
    ) -> Self {
        for candidate in [vpak_lang, lc_all, lc_messages, language, lang]
            .into_iter()
            .flatten()
        {
            let trimmed = candidate.trim();
            if trimmed.is_empty() || trimmed.eq_ignore_ascii_case("C") || trimmed == "POSIX" {
                continue;
            }
            // LANGUAGE can be a colon-separated list like "es:en".
            let first = trimmed.split(':').next().unwrap_or(trimmed);
            if first.to_ascii_lowercase().starts_with("es") {
                return Lang::Es;
            }
            return Lang::En;
        }
        Lang::En
    }

    fn detect_env() -> Self {
        let get = |k: &str| env::var(k).ok();
        Self::detect_from(
            get("VPAK_LANG").as_deref(),
            get("LC_ALL").as_deref(),
            get("LC_MESSAGES").as_deref(),
            get("LANGUAGE").as_deref(),
            get("LANG").as_deref(),
        )
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
enum CliError {
    UnsupportedFlag { cmd: char, flag: char },
    MultipleOperations,
    UnsupportedOperation(char),
    InvalidSCombination,
    CleanTakesNoTargets,
    OrphanListTakesNoTargets,
    OrphanRemoveTakesNoTargets,
    MissingRemoveTargets,
    InvalidQueryCombination,
    DRequiresT(char),
    UnrecognizedOption(String),
    InvalidLang(String),
    MissingLangValue,
    NoElevator,
    MissingSrcTarget,
    IncompatibleSrcCombination,
}

impl CliError {
    fn format(&self, lang: Lang) -> String {
        match (lang, self) {
            (Lang::En, CliError::UnsupportedFlag { cmd, flag }) => {
                format!("unsupported flag for -{cmd}: -{flag}")
            }
            (Lang::Es, CliError::UnsupportedFlag { cmd, flag }) => {
                format!("bandera no soportada para -{cmd}: -{flag}")
            }
            (Lang::En, CliError::MultipleOperations) => {
                "only one operation (-S, -R, or -Q) is allowed".to_string()
            }
            (Lang::Es, CliError::MultipleOperations) => {
                "solo se permite una operación (-S, -R o -Q)".to_string()
            }
            (Lang::En, CliError::UnsupportedOperation(op)) => {
                format!("unsupported operation: -{op}")
            }
            (Lang::Es, CliError::UnsupportedOperation(op)) => {
                format!("operación no soportada: -{op}")
            }
            (Lang::En, CliError::InvalidSCombination) => {
                "cannot combine -c with -s, -i, -u, or -w, or combine -s with -i/-w".to_string()
            }
            (Lang::Es, CliError::InvalidSCombination) => {
                "no se pueden combinar -c con -s, -i, -u o -w, ni combinar -s con -i/-w".to_string()
            }
            (Lang::En, CliError::CleanTakesNoTargets) => {
                "cache cleanup (-Sc) does not accept package targets".to_string()
            }
            (Lang::Es, CliError::CleanTakesNoTargets) => {
                "la limpieza de caché (-Sc) no acepta paquetes".to_string()
            }
            (Lang::En, CliError::OrphanListTakesNoTargets) => {
                "orphan listing (-Qdt) does not accept package targets".to_string()
            }
            (Lang::Es, CliError::OrphanListTakesNoTargets) => {
                "el listado de huérfanos (-Qdt) no acepta paquetes".to_string()
            }
            (Lang::En, CliError::OrphanRemoveTakesNoTargets) => {
                "orphan removal (-Rdt) does not accept package targets".to_string()
            }
            (Lang::Es, CliError::OrphanRemoveTakesNoTargets) => {
                "la limpieza de huérfanos (-Rdt) no acepta paquetes".to_string()
            }
            (Lang::En, CliError::MissingRemoveTargets) => {
                "missing package targets for -R (use -Rdt to remove orphans)".to_string()
            }
            (Lang::Es, CliError::MissingRemoveTargets) => {
                "faltan paquetes para -R (usa -Rdt para limpiar huérfanos)".to_string()
            }
            (Lang::En, CliError::InvalidQueryCombination) => {
                "cannot combine -Qi, -Qs, -Ql, or -Qo".to_string()
            }
            (Lang::Es, CliError::InvalidQueryCombination) => {
                "no se pueden combinar -Qi, -Qs, -Ql o -Qo".to_string()
            }
            (Lang::En, CliError::DRequiresT(cmd)) => {
                format!("unsupported flag for -{cmd}: -d (only valid together with -t)")
            }
            (Lang::Es, CliError::DRequiresT(cmd)) => {
                format!("bandera no soportada para -{cmd}: -d (solo se admite junto a -t)")
            }
            (Lang::En, CliError::UnrecognizedOption(opt)) => {
                format!("unrecognized option: {opt}")
            }
            (Lang::Es, CliError::UnrecognizedOption(opt)) => {
                format!("opción no reconocida: {opt}")
            }
            (Lang::En, CliError::InvalidLang(val)) => {
                format!("unsupported language '{val}' (use 'en' or 'es')")
            }
            (Lang::Es, CliError::InvalidLang(val)) => {
                format!("idioma no soportado '{val}' (usa 'en' o 'es')")
            }
            (Lang::En, CliError::MissingLangValue) => {
                "missing value for --lang (use 'en' or 'es')".to_string()
            }
            (Lang::Es, CliError::MissingLangValue) => {
                "falta el valor para --lang (usa 'en' o 'es')".to_string()
            }
            (Lang::En, CliError::NoElevator) => {
                "root privileges are required for this operation, but neither 'sudo' nor 'doas' was found in PATH".to_string()
            }
            (Lang::Es, CliError::NoElevator) => {
                "se requieren privilegios de root para esta operación, pero no se encontró 'sudo' ni 'doas' en PATH".to_string()
            }
            (Lang::En, CliError::MissingSrcTarget) => {
                "missing package target for --src".to_string()
            }
            (Lang::Es, CliError::MissingSrcTarget) => {
                "falta el paquete para --src".to_string()
            }
            (Lang::En, CliError::IncompatibleSrcCombination) => {
                "--src cannot be combined with -R, -Q, or -S sub-flags (only plain -S is allowed)".to_string()
            }
            (Lang::Es, CliError::IncompatibleSrcCombination) => {
                "--src no se puede combinar con -R, -Q ni sub-banderas de -S (solo se permite -S)".to_string()
            }
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct Plan {
    program: String,
    args: Vec<OsString>,
    needs_root: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct SrcRequest {
    packages: Vec<OsString>,
    noconfirm: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
enum Action {
    Help,
    Version,
    Art,
    Run(Plan),
    Src(SrcRequest),
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct Invocation {
    dry_run: bool,
    quiet: bool,
    lang: Option<Lang>,
    action: Action,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Elevator {
    Sudo,
    Doas,
}

impl Elevator {
    fn binary(self) -> &'static str {
        match self {
            Elevator::Sudo => "sudo",
            Elevator::Doas => "doas",
        }
    }
}

fn make_plan(
    program: &str,
    flag_args: &[&str],
    targets: &[OsString],
    needs_root: bool,
    noconfirm: bool,
) -> Plan {
    let mut args: Vec<OsString> = flag_args.iter().map(OsString::from).collect();
    if noconfirm && matches!(program, XBPS_INSTALL | XBPS_REMOVE) {
        args.push(OsString::from("-y"));
    }
    args.extend(targets.iter().cloned());
    Plan {
        program: program.to_string(),
        args,
        needs_root,
    }
}

fn validate_flags(rest: &str, allowed: &str, cmd: char) -> Result<(), CliError> {
    for ch in rest.chars() {
        if !allowed.contains(ch) {
            return Err(CliError::UnsupportedFlag { cmd, flag: ch });
        }
    }
    Ok(())
}

fn build_plan(flags: &str, targets: Vec<OsString>, noconfirm: bool) -> Result<Action, CliError> {
    let mut command: Option<char> = None;
    let mut rest = String::new();
    for ch in flags.chars() {
        if matches!(ch, 'S' | 'R' | 'Q') {
            if command.is_some() {
                return Err(CliError::MultipleOperations);
            }
            command = Some(ch);
        } else {
            rest.push(ch);
        }
    }

    let Some(cmd) = command else {
        let first = flags.chars().next().unwrap_or('?');
        return Err(CliError::UnsupportedOperation(first));
    };

    let plan = match cmd {
        'S' => plan_s(&rest, targets, noconfirm)?,
        'R' => plan_r(&rest, targets, noconfirm)?,
        'Q' => plan_q(&rest, targets)?,
        _ => unreachable!(),
    };
    Ok(Action::Run(plan))
}

fn plan_s(rest: &str, targets: Vec<OsString>, noconfirm: bool) -> Result<Plan, CliError> {
    validate_flags(rest, "yucsiw", 'S')?;
    let has = |c: char| rest.contains(c);
    let clean = rest.matches('c').count();

    if clean > 0 {
        if has('s') || has('i') || has('u') || has('w') {
            return Err(CliError::InvalidSCombination);
        }
        if !targets.is_empty() {
            return Err(CliError::CleanTakesNoTargets);
        }
        // xbps-remove -O cleans obsolete packages from cache; repeating it
        // also removes uninstalled packages (equivalent to -Scc).
        let mut args = vec![OsString::from("-O")];
        if clean >= 2 {
            args.push(OsString::from("-O"));
        }
        if noconfirm {
            args.push(OsString::from("-y"));
        }
        return Ok(Plan {
            program: XBPS_REMOVE.to_string(),
            args,
            needs_root: true,
        });
    }

    let query_modes = usize::from(has('s')) + usize::from(has('i')) + usize::from(has('w'));
    if query_modes > 1 {
        return Err(CliError::InvalidSCombination);
    }
    if has('s') {
        return Ok(make_plan(XBPS_QUERY, &["-Rs"], &targets, false, false));
    }
    if has('i') {
        return Ok(make_plan(XBPS_QUERY, &["-RS"], &targets, false, false));
    }
    if has('w') {
        return Ok(make_plan(XBPS_INSTALL, &["-SD"], &targets, true, noconfirm));
    }

    if has('u') {
        return Ok(make_plan(XBPS_INSTALL, &["-Su"], &targets, true, noconfirm));
    }

    // -S <pkgs>, -Sy <pkgs>, and -S/-Sy without targets just sync.
    Ok(make_plan(XBPS_INSTALL, &["-S"], &targets, true, noconfirm))
}

fn plan_r(rest: &str, targets: Vec<OsString>, noconfirm: bool) -> Result<Plan, CliError> {
    validate_flags(rest, "snodt", 'R')?;
    let has = |c: char| rest.contains(c);

    if has('d') && !has('t') {
        return Err(CliError::DRequiresT('R'));
    }

    let recursive = has('s') || has('n');
    let orphan_flag = has('o');
    let orphan_only = has('t');

    if orphan_only {
        if !targets.is_empty() {
            return Err(CliError::OrphanRemoveTakesNoTargets);
        }
        let mut args = Vec::new();
        if recursive {
            args.push(OsString::from("-R"));
        }
        args.push(OsString::from("-o"));
        if noconfirm {
            args.push(OsString::from("-y"));
        }
        return Ok(Plan {
            program: XBPS_REMOVE.to_string(),
            args,
            needs_root: true,
        });
    }

    if orphan_flag {
        let mut args = Vec::new();
        if recursive {
            args.push(OsString::from("-R"));
        }
        args.push(OsString::from("-o"));
        if noconfirm {
            args.push(OsString::from("-y"));
        }
        args.extend(targets);
        return Ok(Plan {
            program: XBPS_REMOVE.to_string(),
            args,
            needs_root: true,
        });
    }

    if targets.is_empty() {
        return Err(CliError::MissingRemoveTargets);
    }

    let flag_args: &[&str] = if recursive { &["-R"] } else { &[] };
    Ok(make_plan(XBPS_REMOVE, flag_args, &targets, true, noconfirm))
}

fn plan_q(rest: &str, targets: Vec<OsString>) -> Result<Plan, CliError> {
    validate_flags(rest, "istdlo", 'Q')?;
    let has = |c: char| rest.contains(c);

    let mode_count = usize::from(has('i'))
        + usize::from(has('s'))
        + usize::from(has('l'))
        + usize::from(has('o'));
    if mode_count > 1 {
        return Err(CliError::InvalidQueryCombination);
    }
    if has('i') {
        return Ok(make_plan(XBPS_QUERY, &["-S"], &targets, false, false));
    }
    if has('s') {
        return Ok(make_plan(XBPS_QUERY, &["-s"], &targets, false, false));
    }
    if has('l') {
        return Ok(make_plan(XBPS_QUERY, &["-f"], &targets, false, false));
    }
    if has('o') {
        return Ok(make_plan(XBPS_QUERY, &["-o"], &targets, false, false));
    }
    if has('t') {
        if !targets.is_empty() {
            return Err(CliError::OrphanListTakesNoTargets);
        }
        return Ok(make_plan(XBPS_QUERY, &["-O"], &[], false, false));
    }
    if has('d') {
        return Err(CliError::DRequiresT('Q'));
    }
    if rest.is_empty() {
        return Ok(make_plan(XBPS_QUERY, &["-l"], &targets, false, false));
    }

    Err(CliError::UnsupportedFlag {
        cmd: 'Q',
        flag: rest.chars().next().unwrap_or('?'),
    })
}

fn parse_args<I, T>(args: I) -> Result<Invocation, CliError>
where
    I: IntoIterator<Item = T>,
    T: Into<OsString>,
{
    let mut dry_run = false;
    let mut quiet = false;
    let mut noconfirm = false;
    let mut src_mode = false;
    let mut help = false;
    let mut version = false;
    let mut lang: Option<Lang> = None;
    let mut flags = String::new();
    let mut targets: Vec<OsString> = Vec::new();
    let mut end_of_opts = false;

    let mut iter = args.into_iter();
    while let Some(raw) = iter.next() {
        let arg: OsString = raw.into();
        if end_of_opts {
            targets.push(arg);
            continue;
        }
        let Some(text) = arg.to_str() else {
            targets.push(arg);
            continue;
        };
        match text {
            "--" => end_of_opts = true,
            "--dry-run" => dry_run = true,
            "--noconfirm" => noconfirm = true,
            "--src" => src_mode = true,
            "-q" | "--quiet" => quiet = true,
            "-h" | "--help" => help = true,
            "-V" | "--version" => version = true,
            "--art" | "--btw" => {
                return Ok(Invocation {
                    dry_run,
                    quiet,
                    lang,
                    action: Action::Art,
                });
            }
            "--lang" => {
                let Some(next) = iter.next() else {
                    return Err(CliError::MissingLangValue);
                };
                let next_str = next.into();
                let val = next_str.to_string_lossy();
                lang = Some(
                    Lang::from_code(&val).ok_or_else(|| CliError::InvalidLang(val.into_owned()))?,
                );
            }
            _ if text.starts_with("--lang=") => {
                let val = &text["--lang=".len()..];
                lang = Some(
                    Lang::from_code(val).ok_or_else(|| CliError::InvalidLang(val.to_string()))?,
                );
            }
            _ if text.starts_with("--") => {
                return Err(CliError::UnrecognizedOption(text.to_string()));
            }
            _ if text.starts_with('-') && text.len() > 1 => {
                for ch in text[1..].chars() {
                    if !ch.is_ascii_alphabetic() {
                        return Err(CliError::UnrecognizedOption(text.to_string()));
                    }
                    if ch == 'q' {
                        quiet = true;
                    } else {
                        flags.push(ch);
                    }
                }
            }
            _ => targets.push(arg),
        }
    }

    if help {
        return Ok(Invocation {
            dry_run,
            quiet,
            lang,
            action: Action::Help,
        });
    }
    if version {
        return Ok(Invocation {
            dry_run,
            quiet,
            lang,
            action: Action::Version,
        });
    }
    if src_mode {
        if !flags.is_empty() && flags != "S" {
            return Err(CliError::IncompatibleSrcCombination);
        }
        if targets.is_empty() {
            return Err(CliError::MissingSrcTarget);
        }
        return Ok(Invocation {
            dry_run,
            quiet,
            lang,
            action: Action::Src(SrcRequest {
                packages: targets,
                noconfirm,
            }),
        });
    }
    if flags.is_empty() {
        if targets.is_empty() {
            return Ok(Invocation {
                dry_run,
                quiet,
                lang,
                action: Action::Help,
            });
        }
        return Ok(Invocation {
            dry_run,
            quiet,
            lang,
            action: Action::Run(make_plan(XBPS_INSTALL, &["-S"], &targets, true, noconfirm)),
        });
    }

    let action = build_plan(&flags, targets, noconfirm)?;
    Ok(Invocation {
        dry_run,
        quiet,
        lang,
        action,
    })
}

fn shell_quote(arg: &OsStr) -> String {
    let text = arg.to_string_lossy();
    let safe = !text.is_empty()
        && text.chars().all(|c| {
            c.is_ascii_alphanumeric()
                || matches!(c, '_' | '-' | '.' | '/' | '@' | '+' | ':' | '=' | ',')
        });
    if safe {
        return text.into_owned();
    }
    let mut quoted = String::from("'");
    for ch in text.chars() {
        if ch == '\'' {
            quoted.push_str("'\\''");
        } else {
            quoted.push(ch);
        }
    }
    quoted.push('\'');
    quoted
}

fn format_command(program: &str, args: &[OsString]) -> String {
    let mut parts = vec![shell_quote(OsStr::new(program))];
    parts.extend(args.iter().map(|arg| shell_quote(arg)));
    parts.join(" ")
}

fn select_elevator(
    needs_root: bool,
    uid: u32,
    find: &dyn Fn(&str) -> bool,
) -> Result<Option<Elevator>, CliError> {
    if !needs_root || uid == 0 {
        return Ok(None);
    }
    if find("sudo") {
        return Ok(Some(Elevator::Sudo));
    }
    if find("doas") {
        return Ok(Some(Elevator::Doas));
    }
    Err(CliError::NoElevator)
}

fn final_command(plan: &Plan, elevator: Option<Elevator>) -> (String, Vec<OsString>) {
    match elevator {
        None => (plan.program.clone(), plan.args.clone()),
        Some(elevator) => {
            let mut args = Vec::with_capacity(plan.args.len() + 1);
            args.push(OsString::from(&plan.program));
            args.extend(plan.args.iter().cloned());
            (elevator.binary().to_string(), args)
        }
    }
}

fn is_executable(path: &Path) -> bool {
    fs::metadata(path)
        .map(|meta| meta.is_file() && meta.permissions().mode() & 0o111 != 0)
        .unwrap_or(false)
}

fn find_in_path(name: &str) -> bool {
    env::var_os("PATH")
        .map(|path| env::split_paths(&path).any(|dir| is_executable(&dir.join(name))))
        .unwrap_or(false)
}

#[cfg(unix)]
fn current_uid() -> u32 {
    extern "C" {
        fn getuid() -> u32;
    }
    // SAFETY: getuid() has no side effects and takes no arguments.
    unsafe { getuid() }
}

#[cfg(not(unix))]
fn current_uid() -> u32 {
    1
}

fn use_color() -> bool {
    env::var_os("NO_COLOR").is_none()
}

fn print_banner(program: &str, args: &[OsString], lang: Lang) {
    if !io::stderr().is_terminal() {
        return;
    }
    let label = match lang {
        Lang::En => "Running",
        Lang::Es => "Ejecutando",
    };
    let cmd = format_command(program, args);
    if use_color() {
        eprintln!("\x1b[1;34m::\x1b[0m \x1b[1m{label}:\x1b[0m {cmd}");
    } else {
        eprintln!(":: {label}: {cmd}");
    }
}

/// Runs a non-interactive query command with an animated loading bar on stderr
/// when stderr is a terminal, then writes captured output cleanly.
fn run_query_with_spinner(program: &str, args: &[OsString], lang: Lang) -> ! {
    let mut child = match Command::new(program)
        .args(args)
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
    {
        Ok(child) => child,
        Err(err) => {
            let msg = match lang {
                Lang::En => format!("vpak: failed to execute '{program}': {err}"),
                Lang::Es => format!("vpak: no se pudo ejecutar '{program}': {err}"),
            };
            eprintln!("{msg}");
            std::process::exit(if err.kind() == io::ErrorKind::NotFound {
                127
            } else {
                126
            });
        }
    };

    let stdout_pipe = child.stdout.take();
    let stderr_pipe = child.stderr.take();

    let out_handle = thread::spawn(move || {
        let mut buf = Vec::new();
        if let Some(mut pipe) = stdout_pipe {
            let _ = pipe.read_to_end(&mut buf);
        }
        buf
    });
    let err_handle = thread::spawn(move || {
        let mut buf = Vec::new();
        if let Some(mut pipe) = stderr_pipe {
            let _ = pipe.read_to_end(&mut buf);
        }
        buf
    });

    let frames = ["⠋", "⠙", "⠹", "⠸", "⠼", "⠴", "⠦", "⠧", "⠇", "⠏"];
    let label = match lang {
        Lang::En => "Querying XBPS",
        Lang::Es => "Consultando XBPS",
    };
    let color = use_color();
    let mut step: usize = 0;

    let status = loop {
        match child.try_wait() {
            Ok(Some(status)) => break status,
            Ok(None) => {
                let spinner = frames[step % frames.len()];
                let bar_width = 16;
                let pos = step % bar_width;
                let mouth = if step.is_multiple_of(2) { 'C' } else { 'c' };
                let mut bar = String::with_capacity(bar_width);
                for i in 0..bar_width {
                    if i < pos {
                        bar.push('-');
                    } else if i == pos {
                        bar.push(mouth);
                    } else if (i - pos) % 2 == 1 {
                        bar.push('o');
                    } else {
                        bar.push(' ');
                    }
                }
                let mut stderr = io::stderr().lock();
                if color {
                    let _ = write!(
                        stderr,
                        "\r\x1b[2K\x1b[36m{spinner}\x1b[0m [\x1b[33m{bar}\x1b[0m] {label}..."
                    );
                } else {
                    let _ = write!(stderr, "\r{spinner} [{bar}] {label}...");
                }
                let _ = stderr.flush();
                step = step.wrapping_add(1);
                thread::sleep(Duration::from_millis(75));
            }
            Err(err) => {
                let _ = write!(io::stderr(), "\r\x1b[2K");
                eprintln!("vpak: {err}");
                std::process::exit(1);
            }
        }
    };

    {
        let mut stderr = io::stderr().lock();
        let _ = write!(stderr, "\r\x1b[2K");
        let _ = stderr.flush();
    }

    let out_buf = out_handle.join().unwrap_or_default();
    let err_buf = err_handle.join().unwrap_or_default();

    let _ = io::stdout().write_all(&out_buf);
    let _ = io::stderr().write_all(&err_buf);

    std::process::exit(status.code().unwrap_or(1));
}

fn is_valid_void_packages(dir: &Path) -> bool {
    is_executable(&dir.join("xbps-src")) && dir.join("srcpkgs").is_dir()
}

fn locate_void_packages(
    env_dir: Option<&OsStr>,
    home_dir: Option<&OsStr>,
    is_valid: &dyn Fn(&Path) -> bool,
) -> Result<PathBuf, Vec<PathBuf>> {
    let mut candidates = Vec::new();
    if let Some(dir) = env_dir.filter(|d| !d.is_empty()) {
        candidates.push(PathBuf::from(dir));
    }
    if let Some(home) = home_dir.filter(|h| !h.is_empty()) {
        let home_path = PathBuf::from(home);
        candidates.push(home_path.join("void-packages"));
        candidates.push(home_path.join("src/void-packages"));
        candidates.push(home_path.join("dev/void-packages"));
    }
    candidates.push(PathBuf::from("/opt/void-packages"));
    candidates.push(PathBuf::from("/usr/src/void-packages"));
    candidates.push(PathBuf::from("/var/lib/void-packages"));

    for candidate in &candidates {
        if is_valid(candidate) {
            return Ok(candidate.clone());
        }
    }
    Err(candidates)
}

fn template_has_setting(content: &str, key: &str, expected: &str) -> bool {
    for line in content.lines() {
        let trimmed = line.trim();
        if trimmed.is_empty() || trimmed.starts_with('#') {
            continue;
        }
        let Some((k, raw_val)) = trimmed.split_once('=') else {
            continue;
        };
        if k.trim() != key {
            continue;
        }
        let val_no_comment = raw_val.split('#').next().unwrap_or(raw_val).trim();
        let unquoted = val_no_comment.trim_matches(|c| c == '"' || c == '\'');
        if unquoted == expected {
            return true;
        }
    }
    false
}

fn is_template_restricted(content: &str) -> bool {
    template_has_setting(content, "restricted", "yes")
}

fn template_has_nonfree_repo(content: &str) -> bool {
    template_has_setting(content, "repository", "nonfree")
}

fn conf_allows_restricted(content: &str) -> bool {
    template_has_setting(content, "XBPS_ALLOW_RESTRICTED", "yes")
}

fn build_src_plans(
    void_packages: &Path,
    packages: &[OsString],
    noconfirm: bool,
    include_nonfree: bool,
) -> (Vec<Plan>, Plan) {
    let build_plans = packages
        .iter()
        .map(|pkg| Plan {
            program: "./xbps-src".to_string(),
            args: vec![OsString::from("pkg"), pkg.clone()],
            needs_root: false,
        })
        .collect();

    let mut install_args = Vec::new();
    let main_repo = void_packages.join("hostdir/binpkgs");
    install_args.push(OsString::from(format!(
        "--repository={}",
        main_repo.to_string_lossy()
    )));
    if include_nonfree {
        let nonfree_repo = void_packages.join("hostdir/binpkgs/nonfree");
        install_args.push(OsString::from(format!(
            "--repository={}",
            nonfree_repo.to_string_lossy()
        )));
    }
    if noconfirm {
        install_args.push(OsString::from("-y"));
    }
    install_args.extend(packages.iter().cloned());

    let install_plan = Plan {
        program: XBPS_INSTALL.to_string(),
        args: install_args,
        needs_root: true,
    };

    (build_plans, install_plan)
}

fn run_step_command(
    program: &str,
    args: &[OsString],
    cwd: Option<&Path>,
    extra_env: &[(&str, &str)],
    lang: Lang,
) -> Result<(), i32> {
    let mut cmd = Command::new(program);
    cmd.args(args);
    if let Some(dir) = cwd {
        cmd.current_dir(dir);
    }
    for (k, v) in extra_env {
        cmd.env(k, v);
    }
    match cmd.status() {
        Ok(status) if status.success() => Ok(()),
        Ok(status) => Err(status.code().unwrap_or(1)),
        Err(err) => {
            match lang {
                Lang::En => eprintln!("vpak: failed to execute '{program}': {err}"),
                Lang::Es => eprintln!("vpak: no se pudo ejecutar '{program}': {err}"),
            }
            Err(if err.kind() == io::ErrorKind::NotFound {
                127
            } else {
                126
            })
        }
    }
}

fn confirm_restricted_build(
    restricted_pkgs: &[String],
    conf_path: &Path,
    noconfirm: bool,
    quiet: bool,
    lang: Lang,
) -> Result<(), i32> {
    let pkgs = restricted_pkgs.join(", ");
    if noconfirm {
        if !quiet {
            match lang {
                Lang::En => eprintln!(
                    "vpak: restricted template ({pkgs}); passing XBPS_ALLOW_RESTRICTED=yes for this build"
                ),
                Lang::Es => eprintln!(
                    "vpak: plantilla restricted ({pkgs}); usando XBPS_ALLOW_RESTRICTED=yes para esta compilación"
                ),
            }
        }
        return Ok(());
    }

    if !io::stdin().is_terminal() {
        match lang {
            Lang::En => eprintln!(
                "vpak: package(s) '{pkgs}' are restricted. Add 'XBPS_ALLOW_RESTRICTED=yes' to {} or pass --noconfirm.",
                conf_path.display()
            ),
            Lang::Es => eprintln!(
                "vpak: el/los paquete(s) '{pkgs}' son restricted. Añade 'XBPS_ALLOW_RESTRICTED=yes' a {} o usa --noconfirm.",
                conf_path.display()
            ),
        }
        return Err(1);
    }

    match lang {
        Lang::En => {
            eprintln!("vpak: package(s) '{pkgs}' are marked as restricted in void-packages.");
            eprint!("Pass XBPS_ALLOW_RESTRICTED=yes to xbps-src for this build? [y/N] ");
        }
        Lang::Es => {
            eprintln!(
                "vpak: el/los paquete(s) '{pkgs}' están marcados como restricted en void-packages."
            );
            eprint!("¿Pasar XBPS_ALLOW_RESTRICTED=yes a xbps-src para esta compilación? [s/N] ");
        }
    }
    let _ = io::stderr().flush();

    let mut answer = String::new();
    if io::stdin().read_line(&mut answer).is_err() {
        return Err(1);
    }
    let trimmed = answer.trim().to_ascii_lowercase();
    let accepted = matches!(trimmed.as_str(), "y" | "yes" | "s" | "si" | "sí");
    if accepted {
        return Ok(());
    }

    match lang {
        Lang::En => eprintln!(
            "vpak: aborted. To allow restricted packages, add 'XBPS_ALLOW_RESTRICTED=yes' to {} or run with XBPS_ALLOW_RESTRICTED=yes.",
            conf_path.display()
        ),
        Lang::Es => eprintln!(
            "vpak: abortado. Para permitir paquetes restricted, añade 'XBPS_ALLOW_RESTRICTED=yes' a {} o ejecuta con XBPS_ALLOW_RESTRICTED=yes.",
            conf_path.display()
        ),
    }
    Err(1)
}

fn execute_src(req: &SrcRequest, dry_run: bool, quiet: bool, lang: Lang) -> i32 {
    let void_packages = match locate_void_packages(
        env::var_os("VOID_PACKAGES_DIR").as_deref(),
        env::var_os("HOME").as_deref(),
        &is_valid_void_packages,
    ) {
        Ok(dir) => dir,
        Err(searched) => {
            let paths: Vec<String> = searched
                .iter()
                .map(|p| p.to_string_lossy().into_owned())
                .collect();
            let joined = paths.join(", ");
            match lang {
                Lang::En => eprintln!(
                    "vpak: could not find void-packages (checked: {joined}). Set VOID_PACKAGES_DIR or clone void-packages."
                ),
                Lang::Es => eprintln!(
                    "vpak: no se encontró void-packages (rutas comprobadas: {joined}). Define VOID_PACKAGES_DIR o clona void-packages."
                ),
            }
            return 1;
        }
    };

    let mut restricted_pkgs = Vec::new();
    let mut needs_nonfree_repo = void_packages.join("hostdir/binpkgs/nonfree").is_dir();

    for pkg in &req.packages {
        let pkg_str = pkg.to_string_lossy();
        let template_path = void_packages.join("srcpkgs").join(pkg).join("template");
        let content = match fs::read_to_string(&template_path) {
            Ok(c) => c,
            Err(err) => {
                match lang {
                    Lang::En => eprintln!(
                        "vpak: template for '{pkg_str}' not found at {} ({err})",
                        template_path.display()
                    ),
                    Lang::Es => eprintln!(
                        "vpak: no se encontró la plantilla para '{pkg_str}' en {} ({err})",
                        template_path.display()
                    ),
                }
                return 1;
            }
        };
        if is_template_restricted(&content) {
            restricted_pkgs.push(pkg_str.into_owned());
        }
        if template_has_nonfree_repo(&content) {
            needs_nonfree_repo = true;
        }
    }

    let conf_path = void_packages.join("etc/conf");
    let env_restricted = env::var("XBPS_ALLOW_RESTRICTED")
        .map(|v| v.trim() == "yes")
        .unwrap_or(false);
    let conf_restricted = fs::read_to_string(&conf_path)
        .map(|c| conf_allows_restricted(&c))
        .unwrap_or(false);
    let needs_restricted_env = !restricted_pkgs.is_empty() && !env_restricted && !conf_restricted;

    let (build_plans, install_plan) = build_src_plans(
        &void_packages,
        &req.packages,
        req.noconfirm,
        needs_nonfree_repo,
    );

    let uid = current_uid();
    let elevator = match select_elevator(install_plan.needs_root, uid, &find_in_path) {
        Ok(elevator) => elevator,
        Err(err) => {
            eprintln!("vpak: {}", err.format(lang));
            return 1;
        }
    };
    let (install_program, install_args) = final_command(&install_plan, elevator);

    if dry_run {
        if needs_restricted_env && !quiet {
            let pkgs = restricted_pkgs.join(", ");
            match lang {
                Lang::En => eprintln!(
                    "vpak: note: '{pkgs}' is restricted (would require XBPS_ALLOW_RESTRICTED=yes)"
                ),
                Lang::Es => eprintln!(
                    "vpak: nota: '{pkgs}' es restricted (requerirá XBPS_ALLOW_RESTRICTED=yes)"
                ),
            }
        }
        for plan in &build_plans {
            println!(
                "cd {} && {}",
                shell_quote(void_packages.as_os_str()),
                format_command(&plan.program, &plan.args)
            );
        }
        println!("{}", format_command(&install_program, &install_args));
        return 0;
    }

    let mut extra_env: Vec<(&str, &str)> = Vec::new();
    if needs_restricted_env {
        if let Err(code) =
            confirm_restricted_build(&restricted_pkgs, &conf_path, req.noconfirm, quiet, lang)
        {
            return code;
        }
        extra_env.push(("XBPS_ALLOW_RESTRICTED", "yes"));
    }

    for plan in &build_plans {
        if !quiet {
            print_banner(&plan.program, &plan.args, lang);
        }
        if let Err(code) = run_step_command(
            &plan.program,
            &plan.args,
            Some(&void_packages),
            &extra_env,
            lang,
        ) {
            return code;
        }
    }

    // Re-check nonfree repo after build in case a dependency created it.
    let final_nonfree =
        needs_nonfree_repo || void_packages.join("hostdir/binpkgs/nonfree").is_dir();
    let (_, final_install_plan) =
        build_src_plans(&void_packages, &req.packages, req.noconfirm, final_nonfree);
    let (install_program, install_args) = final_command(&final_install_plan, elevator);

    if !quiet {
        print_banner(&install_program, &install_args, lang);
    }
    if let Err(code) = run_step_command(&install_program, &install_args, None, &[], lang) {
        return code;
    }
    0
}

#[cfg(unix)]
fn exec_command(program: &str, args: &[OsString], lang: Lang) -> ! {
    use std::os::unix::process::CommandExt;

    let err = Command::new(program).args(args).exec();
    match lang {
        Lang::En => eprintln!("vpak: failed to execute '{program}': {err}"),
        Lang::Es => eprintln!("vpak: no se pudo ejecutar '{program}': {err}"),
    }
    std::process::exit(if err.kind() == io::ErrorKind::NotFound {
        127
    } else {
        126
    });
}

#[cfg(not(unix))]
fn exec_command(program: &str, args: &[OsString], lang: Lang) -> ! {
    match Command::new(program).args(args).status() {
        Ok(status) => std::process::exit(status.code().unwrap_or(1)),
        Err(err) => {
            match lang {
                Lang::En => eprintln!("vpak: failed to execute '{program}': {err}"),
                Lang::Es => eprintln!("vpak: no se pudo ejecutar '{program}': {err}"),
            }
            std::process::exit(127);
        }
    }
}

fn pick_random_index(len: usize) -> usize {
    let nanos = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.subsec_nanos() as usize)
        .unwrap_or(0);
    let pid = std::process::id() as usize;
    (nanos ^ pid.wrapping_mul(2654435761)) % len
}

fn print_random_art(lang: Lang) {
    const ARTS: &[(&str, &str, &str)] = &[
        (
            r#"   .---.
  / o   \   o  o  o
  |   <  |
  \     /
   '---'"#,
            "Void Linux + XBPS + void-packages in one command.",
            "Void Linux + XBPS + void-packages en un solo comando.",
        ),
        (
            r#"    .-"""-.
   / .===. \
   \/ 6 6 \/   [vpak]
   ( \___/ )
  ___ooo___"#,
            "XBPS does the heavy lifting; vpak just translates.",
            "XBPS hace el trabajo pesado; vpak solo traduce.",
        ),
        (
            r#"   /\_/\
  ( o.o )  > -Syu?
   > ^ <"#,
            "Zero systemd, zero dependencies, 100% Void.",
            "Cero systemd, cero dependencias, 100% Void.",
        ),
        (
            r#"    .--.
   |o_o |
   |:_/ |   pacman -> xbps
  //   \ \
 (|     | )
/'\_   _/`\"#,
            "Feeding packages into the Void...",
            "Lanzando paquetes al Vacío...",
        ),
    ];

    let (art, en_msg, es_msg) = ARTS[pick_random_index(ARTS.len())];
    let msg = match lang {
        Lang::En => en_msg,
        Lang::Es => es_msg,
    };
    if use_color() && io::stdout().is_terminal() {
        println!("\x1b[36m{art}\x1b[0m\n\x1b[2m{msg}\x1b[0m\n");
    } else {
        println!("{art}\n{msg}\n");
    }
}

fn print_help(lang: Lang) {
    if io::stdout().is_terminal() {
        print_random_art(lang);
    }
    match lang {
        Lang::En => println!(
            "\
vpak — unified CLI for XBPS and void-packages (Void Linux)

Usage:
  Install & Upgrade:
    vpak [options] <pkg>...            Install packages (same as -S)
    vpak [options] -S <pkg>...         Install packages
    vpak [options] --src <pkg>...      Build from void-packages and install
    vpak [options] -Syu | -Su | -Sy    Upgrade system / sync repositories
    vpak [options] -Sw <pkg>...        Download packages without installing

  Remove & Clean:
    vpak [options] -R <pkg>...         Remove packages
    vpak [options] -Rs | -Rns <pkg>... Remove packages recursively
    vpak [options] -Rdt | -Ro          Remove orphan packages
    vpak [options] -Sc                 Clean package cache (-Scc cleans all)

  Query & Info:
    vpak [options] -Ss <term>          Search repositories
    vpak [options] -Qs <term>          Search installed packages
    vpak [options] -Q                  List installed packages
    vpak [options] -Qi <pkg>           Show installed package info
    vpak [options] -Si <pkg>           Show repository package info
    vpak [options] -Ql <pkg>           List files owned by installed package
    vpak [options] -Qo <path>          Find package owning a file
    vpak [options] -Qdt                List orphan packages

  Meta:
    vpak -h | --help                   Show this help
    vpak -V | --version                Show version

Options:
  --dry-run                            Print exact commands without running them
  --noconfirm                          Assume yes to prompts (passes -y to XBPS)
  -q, --quiet                          Suppress vpak banner and loading bar
  --lang <en|es>                       Override language (or VPAK_LANG=en|es)
  --art, --btw                         Show random ASCII art
  --                                   End of options (for names starting with -)

Source builds (--src):
  Builds each <pkg> with './xbps-src pkg <pkg>' and installs it from
  hostdir/binpkgs (adding hostdir/binpkgs/nonfree automatically if needed).

  void-packages lookup order:
    1. $VOID_PACKAGES_DIR
    2. ~/void-packages, ~/src/void-packages, ~/dev/void-packages
    3. /opt/void-packages, /usr/src/void-packages, /var/lib/void-packages

  Notes:
    - Detects 'restricted=yes' templates and prompts to pass
      XBPS_ALLOW_RESTRICTED=yes (auto-accepted with --noconfirm or etc/conf).
    - Can be combined with -S, --dry-run, --noconfirm, and -q/--quiet.
    - Cannot be combined with -R, -Q, or -S sub-flags (-Ss, -Su, etc.).
    - Example: vpak --src --noconfirm google-chrome

XBPS equivalents:
  <pkgs> / -S <pkgs>   ->  xbps-install -S <pkgs>
  -Syu / -Su           ->  xbps-install -Su
  -Sy                  ->  xbps-install -S
  -Sw <pkgs>           ->  xbps-install -SD <pkgs>
  -R <pkgs>            ->  xbps-remove <pkgs>
  -Rs / -Rns <pkgs>    ->  xbps-remove -R <pkgs>
  -Rdt / -Ro           ->  xbps-remove -o
  -Sc                  ->  xbps-remove -O      (-Scc -> -O -O)
  -Ss <term>           ->  xbps-query -Rs <term>
  -Qs <term>           ->  xbps-query -s <term>
  -Q                   ->  xbps-query -l
  -Qi <pkg>            ->  xbps-query -S <pkg>
  -Si <pkg>            ->  xbps-query -RS <pkg>
  -Ql <pkg>            ->  xbps-query -f <pkg>
  -Qo <path>           ->  xbps-query -o <path>
  -Qdt                 ->  xbps-query -O"
        ),
        Lang::Es => println!(
            "\
vpak — CLI unificada para XBPS y void-packages (Void Linux)

Uso:
  Instalar y actualizar:
    vpak [opciones] <paquete>...       Instala paquetes (igual que -S)
    vpak [opciones] -S <paquete>...    Instala paquetes
    vpak [opciones] --src <paquete>... Compila desde void-packages e instala
    vpak [opciones] -Syu | -Su | -Sy   Actualiza el sistema / sincroniza repos
    vpak [opciones] -Sw <paquete>...   Descarga paquetes sin instalarlos

  Desinstalar y limpiar:
    vpak [opciones] -R <paquete>...    Desinstala paquetes
    vpak [opciones] -Rs|-Rns <paq>...  Desinstala recursivamente
    vpak [opciones] -Rdt | -Ro         Elimina paquetes huérfanos
    vpak [opciones] -Sc                Limpia la caché (-Scc limpia todo)

  Consultas e información:
    vpak [opciones] -Ss <término>      Busca en los repositorios
    vpak [opciones] -Qs <término>      Busca entre paquetes instalados
    vpak [opciones] -Q                 Lista paquetes instalados
    vpak [opciones] -Qi <paquete>      Información de un paquete instalado
    vpak [opciones] -Si <paquete>      Información de un paquete en repos
    vpak [opciones] -Ql <paquete>      Lista los archivos de un paquete instalado
    vpak [opciones] -Qo <ruta>         Busca qué paquete posee un archivo
    vpak [opciones] -Qdt               Lista paquetes huérfanos

  Otros:
    vpak -h | --help                   Muestra esta ayuda
    vpak -V | --version                Muestra la versión

Opciones:
  --dry-run                            Imprime los comandos exactos sin ejecutar
  --noconfirm                          Acepta confirmaciones automáticamente (-y)
  -q, --quiet                          Oculta el banner y la barra de carga
  --lang <en|es>                       Fuerza el idioma (o VPAK_LANG=en|es)
  --art, --btw                         Muestra arte ASCII aleatorio
  --                                   Fin de opciones (nombres con -)

Compilación desde fuente (--src):
  Compila cada <paquete> con './xbps-src pkg <paquete>' e instala desde
  hostdir/binpkgs (añadiendo hostdir/binpkgs/nonfree si hace falta).

  Orden de búsqueda de void-packages:
    1. $VOID_PACKAGES_DIR
    2. ~/void-packages, ~/src/void-packages, ~/dev/void-packages
    3. /opt/void-packages, /usr/src/void-packages, /var/lib/void-packages

  Notas:
    - Detecta plantillas con 'restricted=yes' y pregunta si pasar
      XBPS_ALLOW_RESTRICTED=yes (automático con --noconfirm o etc/conf).
    - Compatible con -S, --dry-run, --noconfirm y -q/--quiet.
    - No se combina con -R, -Q ni sub-banderas de -S (-Ss, -Su, etc.).
    - Ejemplo: vpak --src --noconfirm google-chrome

Equivalencias XBPS:
  <paquetes> / -S <paquetes>  ->  xbps-install -S <paquetes>
  -Syu / -Su                  ->  xbps-install -Su
  -Sy                         ->  xbps-install -S
  -Sw <paquetes>              ->  xbps-install -SD <paquetes>
  -R <paquetes>               ->  xbps-remove <paquetes>
  -Rs / -Rns <paquetes>       ->  xbps-remove -R <paquetes>
  -Rdt / -Ro                  ->  xbps-remove -o
  -Sc                         ->  xbps-remove -O      (-Scc -> -O -O)
  -Ss <término>               ->  xbps-query -Rs <término>
  -Qs <término>               ->  xbps-query -s <término>
  -Q                          ->  xbps-query -l
  -Qi <paquete>               ->  xbps-query -S <paquete>
  -Si <paquete>               ->  xbps-query -RS <paquete>
  -Ql <paquete>               ->  xbps-query -f <paquete>
  -Qo <ruta>                  ->  xbps-query -o <ruta>
  -Qdt                        ->  xbps-query -O"
        ),
    }
}

fn main() {
    let default_lang = Lang::detect_env();

    let invocation = match parse_args(env::args_os().skip(1)) {
        Ok(invocation) => invocation,
        Err(err) => {
            let msg = err.format(default_lang);
            eprintln!("vpak: {msg}");
            match default_lang {
                Lang::En => eprintln!("Try 'vpak --help' for usage."),
                Lang::Es => eprintln!("Prueba 'vpak --help' para ver el uso."),
            }
            std::process::exit(2);
        }
    };

    let lang = invocation.lang.unwrap_or(default_lang);

    match invocation.action {
        Action::Help => print_help(lang),
        Action::Version => println!("vpak {}", env!("CARGO_PKG_VERSION")),
        Action::Art => print_random_art(lang),
        Action::Run(plan) => {
            let uid = current_uid();
            let elevator = match select_elevator(plan.needs_root, uid, &find_in_path) {
                Ok(elevator) => elevator,
                Err(err) => {
                    eprintln!("vpak: {}", err.format(lang));
                    std::process::exit(1);
                }
            };
            let (program, args) = final_command(&plan, elevator);
            if invocation.dry_run {
                println!("{}", format_command(&program, &args));
                return;
            }
            if !invocation.quiet && plan.program == XBPS_QUERY && io::stderr().is_terminal() {
                run_query_with_spinner(&program, &args, lang);
            }
            if !invocation.quiet {
                print_banner(&program, &args, lang);
            }
            exec_command(&program, &args, lang);
        }
        Action::Src(req) => {
            let code = execute_src(&req, invocation.dry_run, invocation.quiet, lang);
            if code != 0 {
                std::process::exit(code);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn run(args: &[&str]) -> Invocation {
        parse_args(args.iter().copied()).expect("parsing should succeed")
    }

    fn plan(args: &[&str]) -> Plan {
        match run(args).action {
            Action::Run(plan) => plan,
            other => panic!("expected Action::Run, got {other:?}"),
        }
    }

    fn strs(args: &[&str]) -> Vec<OsString> {
        args.iter().map(OsString::from).collect()
    }

    fn assert_plan(args: &[&str], program: &str, expected_args: &[&str], needs_root: bool) {
        let actual = plan(args);
        assert_eq!(
            actual,
            Plan {
                program: program.to_string(),
                args: strs(expected_args),
                needs_root,
            },
            "args: {args:?}"
        );
    }

    fn render(args: &[&str], uid: u32, has_sudo: bool, has_doas: bool) -> String {
        let invocation = parse_args(args.iter().copied()).unwrap();
        assert!(invocation.dry_run, "render tests use --dry-run");
        let plan = match invocation.action {
            Action::Run(plan) => plan,
            other => panic!("expected Action::Run, got {other:?}"),
        };
        let find = |name: &str| match name {
            "sudo" => has_sudo,
            "doas" => has_doas,
            _ => false,
        };
        let elevator = select_elevator(plan.needs_root, uid, &find).unwrap();
        let (program, args) = final_command(&plan, elevator);
        format_command(&program, &args)
    }

    #[test]
    fn no_args_shows_help() {
        assert_eq!(
            parse_args(std::iter::empty::<&str>()).unwrap(),
            Invocation {
                dry_run: false,
                quiet: false,
                lang: None,
                action: Action::Help,
            }
        );
    }

    #[test]
    fn help_and_version() {
        assert_eq!(run(&["-h"]).action, Action::Help);
        assert_eq!(run(&["--help"]).action, Action::Help);
        assert_eq!(run(&["-V"]).action, Action::Version);
        assert_eq!(run(&["--version"]).action, Action::Version);
        assert_eq!(run(&["--art"]).action, Action::Art);
        assert_eq!(run(&["--btw"]).action, Action::Art);
        assert!(run(&["--dry-run", "-h"]).dry_run);
    }

    #[test]
    fn install_without_flags() {
        assert_plan(&["firefox"], "xbps-install", &["-S", "firefox"], true);
        assert_plan(
            &["firefox", "git"],
            "xbps-install",
            &["-S", "firefox", "git"],
            true,
        );
    }

    #[test]
    fn install_with_s_and_w() {
        assert_plan(
            &["-S", "fastfetch"],
            "xbps-install",
            &["-S", "fastfetch"],
            true,
        );
        assert_plan(&["-S", "-y"], "xbps-install", &["-S"], true);
        assert_plan(&["-Sy", "git"], "xbps-install", &["-S", "git"], true);
        assert_plan(&["-S"], "xbps-install", &["-S"], true);
        assert_plan(&["-Sw", "git"], "xbps-install", &["-SD", "git"], true);
        assert_plan(&["-Syw", "git"], "xbps-install", &["-SD", "git"], true);
    }

    #[test]
    fn noconfirm_passes_y_to_mutating_commands() {
        assert_plan(
            &["--noconfirm", "firefox"],
            "xbps-install",
            &["-S", "-y", "firefox"],
            true,
        );
        assert_plan(
            &["-Syu", "--noconfirm"],
            "xbps-install",
            &["-Su", "-y"],
            true,
        );
        assert_plan(
            &["-Rns", "--noconfirm", "foo"],
            "xbps-remove",
            &["-R", "-y", "foo"],
            true,
        );
        assert_plan(&["-Sc", "--noconfirm"], "xbps-remove", &["-O", "-y"], true);
        assert_plan(
            &["-Ss", "--noconfirm", "vim"],
            "xbps-query",
            &["-Rs", "vim"],
            false,
        );
    }

    #[test]
    fn system_upgrade() {
        assert_plan(&["-Syu"], "xbps-install", &["-Su"], true);
        assert_plan(&["-Su"], "xbps-install", &["-Su"], true);
        assert_plan(&["-Sy"], "xbps-install", &["-S"], true);
        assert_plan(&["-S", "-y", "-u"], "xbps-install", &["-Su"], true);
        assert_plan(&["-ySu"], "xbps-install", &["-Su"], true);
        assert_plan(&["-Syyu"], "xbps-install", &["-Su"], true);
    }

    #[test]
    fn remove_packages() {
        assert_plan(&["-R", "foo"], "xbps-remove", &["foo"], true);
        assert_plan(&["-Rs", "foo"], "xbps-remove", &["-R", "foo"], true);
        assert_plan(&["-Rns", "foo"], "xbps-remove", &["-R", "foo"], true);
        assert_plan(
            &["-R", "-n", "-s", "foo", "bar"],
            "xbps-remove",
            &["-R", "foo", "bar"],
            true,
        );
        assert_plan(&["-Ro", "foo"], "xbps-remove", &["-o", "foo"], true);
        assert_plan(&["-Rso", "foo"], "xbps-remove", &["-R", "-o", "foo"], true);
    }

    #[test]
    fn orphans_and_cache() {
        assert_plan(&["-Rdt"], "xbps-remove", &["-o"], true);
        assert_plan(&["-Rsdt"], "xbps-remove", &["-R", "-o"], true);
        assert_plan(&["-Qdt"], "xbps-query", &["-O"], false);
        assert_plan(&["-Sc"], "xbps-remove", &["-O"], true);
        assert_plan(&["-Scc"], "xbps-remove", &["-O", "-O"], true);
        assert_plan(&["-S", "-c"], "xbps-remove", &["-O"], true);
    }

    #[test]
    fn queries_never_need_root() {
        assert_plan(&["-Ss", "neovim"], "xbps-query", &["-Rs", "neovim"], false);
        assert_plan(&["-Qs", "neovim"], "xbps-query", &["-s", "neovim"], false);
        assert_plan(&["-Q"], "xbps-query", &["-l"], false);
        assert_plan(&["-Qi", "firefox"], "xbps-query", &["-S", "firefox"], false);
        assert_plan(
            &["-Si", "firefox"],
            "xbps-query",
            &["-RS", "firefox"],
            false,
        );
        assert_plan(&["-Ql", "git"], "xbps-query", &["-f", "git"], false);
        assert_plan(
            &["-Qo", "/usr/bin/ls"],
            "xbps-query",
            &["-o", "/usr/bin/ls"],
            false,
        );
        assert_plan(&["-Qdt"], "xbps-query", &["-O"], false);
        assert_plan(&["-Q", "-i", "bash"], "xbps-query", &["-S", "bash"], false);
    }

    #[test]
    fn dry_run_and_quiet_anywhere() {
        assert!(run(&["--dry-run", "-Syu"]).dry_run);
        assert!(run(&["-Syu", "--dry-run"]).dry_run);
        assert!(run(&["firefox", "--dry-run"]).dry_run);
        assert!(run(&["-q", "-Q"]).quiet);
        assert!(run(&["--quiet", "-Syu"]).quiet);
        assert!(!run(&["--", "--dry-run"]).dry_run);
        assert_plan(
            &["--", "--dry-run"],
            "xbps-install",
            &["-S", "--dry-run"],
            true,
        );
    }

    #[test]
    fn privilege_elevation() {
        let has_sudo = |name: &str| name == "sudo";
        let only_doas = |name: &str| name == "doas";
        let neither = |_: &str| false;

        assert_eq!(
            select_elevator(true, 1000, &has_sudo).unwrap(),
            Some(Elevator::Sudo)
        );
        assert_eq!(
            select_elevator(true, 1000, &only_doas).unwrap(),
            Some(Elevator::Doas)
        );
        assert!(select_elevator(true, 1000, &neither).is_err());
        assert_eq!(select_elevator(true, 0, &neither).unwrap(), None);
        assert_eq!(select_elevator(false, 1000, &has_sudo).unwrap(), None);
    }

    #[test]
    fn sudo_has_priority_over_doas() {
        let both = |name: &str| name == "sudo" || name == "doas";
        assert_eq!(
            select_elevator(true, 1000, &both).unwrap(),
            Some(Elevator::Sudo)
        );
    }

    #[test]
    fn render_full_dry_run() {
        assert_eq!(
            render(&["--dry-run", "firefox"], 1000, true, true),
            "sudo xbps-install -S firefox"
        );
        assert_eq!(
            render(&["--dry-run", "firefox"], 1000, false, true),
            "doas xbps-install -S firefox"
        );
        assert_eq!(
            render(&["--dry-run", "firefox"], 0, false, false),
            "xbps-install -S firefox"
        );
        assert_eq!(
            render(&["--dry-run", "-Ss", "neovim"], 1000, true, true),
            "xbps-query -Rs neovim"
        );
        assert_eq!(
            render(&["--dry-run", "-Sc"], 1000, true, true),
            "sudo xbps-remove -O"
        );
        assert_eq!(
            render(&["--dry-run", "-Syu"], 1000, true, true),
            "sudo xbps-install -Su"
        );
        assert_eq!(
            render(&["--dry-run", "-Rns", "foo"], 1000, true, true),
            "sudo xbps-remove -R foo"
        );
        assert_eq!(
            render(&["--dry-run", "-Q"], 1000, true, true),
            "xbps-query -l"
        );
    }

    #[test]
    fn quoting_special_args() {
        assert_eq!(shell_quote(OsStr::new("simple-1.0_2")), "simple-1.0_2");
        assert_eq!(shell_quote(OsStr::new("with space")), "'with space'");
        assert_eq!(shell_quote(OsStr::new("it's")), "'it'\\''s'");
        assert_eq!(shell_quote(OsStr::new("")), "''");
        assert_eq!(
            render(&["--dry-run", "foo bar"], 0, false, false),
            "xbps-install -S 'foo bar'"
        );
    }

    #[test]
    fn parse_errors() {
        let cases: &[&[&str]] = &[
            &["-x", "foo"],
            &["-Z"],
            &["--unknown"],
            &["-S", "-s", "-i"],
            &["-Ssi"],
            &["-Ss", "-i"],
            &["-Swi"],
            &["-R"],
            &["-Rdt", "foo"],
            &["-Rd", "foo"],
            &["-Sc", "foo"],
            &["-Scu"],
            &["-Scw"],
            &["-Qi", "-Qs"],
            &["-Ql", "-Qo"],
            &["-Qd"],
            &["-Qdt", "foo"],
            &["-Qx"],
            &["--lang", "fr"],
            &["--lang=de"],
            &["--lang"],
        ];
        for case in cases {
            assert!(
                parse_args(case.iter().copied()).is_err(),
                "expected error for {case:?}"
            );
        }
    }

    #[test]
    fn language_auto_detection_and_override() {
        assert_eq!(
            Lang::detect_from(None, None, None, None, Some("es_MX.UTF-8")),
            Lang::Es
        );
        assert_eq!(
            Lang::detect_from(None, Some("es_ES.UTF-8"), None, None, Some("en_US.UTF-8")),
            Lang::Es
        );
        assert_eq!(
            Lang::detect_from(Some("en"), None, None, None, Some("es_ES.UTF-8")),
            Lang::En
        );
        assert_eq!(
            Lang::detect_from(None, None, None, Some("es:en"), None),
            Lang::Es
        );
        assert_eq!(
            Lang::detect_from(None, Some("C"), None, None, Some("es_AR.UTF-8")),
            Lang::Es
        );
        assert_eq!(
            Lang::detect_from(None, None, None, None, Some("en_US.UTF-8")),
            Lang::En
        );
        assert_eq!(Lang::detect_from(None, None, None, None, None), Lang::En);

        assert_eq!(run(&["--lang=es", "-h"]).lang, Some(Lang::Es));
        assert_eq!(run(&["--lang", "en", "-V"]).lang, Some(Lang::En));
    }

    #[test]
    fn localized_error_messages() {
        let err = parse_args(["-Sx"]).unwrap_err();
        assert!(err.format(Lang::En).contains("unsupported flag"));
        assert!(err.format(Lang::Es).contains("bandera no soportada"));
    }

    #[test]
    fn double_dash_leading_hyphen_packages() {
        assert_plan(&["--", "-weird"], "xbps-install", &["-S", "-weird"], true);
        assert_plan(&["-R", "--", "-weird"], "xbps-remove", &["-weird"], true);
    }

    #[test]
    fn multiple_search_terms() {
        assert_plan(
            &["-Ss", "rust", "python"],
            "xbps-query",
            &["-Rs", "rust", "python"],
            false,
        );
        assert_plan(
            &["-Qi", "git", "bash"],
            "xbps-query",
            &["-S", "git", "bash"],
            false,
        );
    }

    #[test]
    fn src_parsing_and_flags() {
        assert_eq!(
            run(&["--src", "google-chrome"]).action,
            Action::Src(SrcRequest {
                packages: strs(&["google-chrome"]),
                noconfirm: false,
            })
        );
        assert_eq!(
            run(&["-S", "--src", "google-chrome"]).action,
            Action::Src(SrcRequest {
                packages: strs(&["google-chrome"]),
                noconfirm: false,
            })
        );
        let inv = run(&[
            "--src",
            "-S",
            "--dry-run",
            "--noconfirm",
            "-q",
            "foo",
            "bar",
        ]);
        assert!(inv.dry_run);
        assert!(inv.quiet);
        assert_eq!(
            inv.action,
            Action::Src(SrcRequest {
                packages: strs(&["foo", "bar"]),
                noconfirm: true,
            })
        );
    }

    #[test]
    fn src_parse_errors_and_localization() {
        let missing = parse_args(["--src"]).unwrap_err();
        assert_eq!(missing, CliError::MissingSrcTarget);
        assert!(missing.format(Lang::En).contains("missing package target"));
        assert!(missing.format(Lang::Es).contains("falta el paquete"));

        assert_eq!(
            parse_args(["-S", "--src"]).unwrap_err(),
            CliError::MissingSrcTarget
        );

        let incompatible_cases: &[&[&str]] = &[
            &["-R", "--src", "foo"],
            &["-Q", "--src", "foo"],
            &["-Ss", "--src", "foo"],
            &["-Sr", "--src", "foo"],
            &["-Sc", "--src", "foo"],
            &["-Su", "--src", "foo"],
        ];
        for case in incompatible_cases {
            let err = parse_args(case.iter().copied()).unwrap_err();
            assert_eq!(err, CliError::IncompatibleSrcCombination, "case: {case:?}");
            assert!(err.format(Lang::En).contains("--src cannot be combined"));
            assert!(err.format(Lang::Es).contains("--src no se puede combinar"));
        }
    }

    #[test]
    fn src_plans_and_elevation() {
        let vp = Path::new("/home/void/void-packages");
        let (builds, install) = build_src_plans(vp, &strs(&["google-chrome"]), true, true);

        assert_eq!(builds.len(), 1);
        assert_eq!(builds[0].program, "./xbps-src");
        assert_eq!(builds[0].args, strs(&["pkg", "google-chrome"]));
        assert!(!builds[0].needs_root);

        assert_eq!(install.program, "xbps-install");
        assert_eq!(
            install.args,
            strs(&[
                "--repository=/home/void/void-packages/hostdir/binpkgs",
                "--repository=/home/void/void-packages/hostdir/binpkgs/nonfree",
                "-y",
                "google-chrome",
            ])
        );
        assert!(install.needs_root);

        let has_sudo = |name: &str| name == "sudo";
        assert_eq!(
            select_elevator(builds[0].needs_root, 1000, &has_sudo).unwrap(),
            None
        );
        assert_eq!(
            select_elevator(install.needs_root, 1000, &has_sudo).unwrap(),
            Some(Elevator::Sudo)
        );

        let (prog, args) = final_command(&install, Some(Elevator::Sudo));
        assert_eq!(
            format_command(&prog, &args),
            "sudo xbps-install --repository=/home/void/void-packages/hostdir/binpkgs --repository=/home/void/void-packages/hostdir/binpkgs/nonfree -y google-chrome"
        );
    }

    #[test]
    fn locate_void_packages_order() {
        let env_dir = OsStr::new("/custom/vp");
        let home_dir = OsStr::new("/home/alice");

        let found_env = locate_void_packages(Some(env_dir), Some(home_dir), &|p| {
            p == Path::new("/custom/vp")
        })
        .unwrap();
        assert_eq!(found_env, PathBuf::from("/custom/vp"));

        let found_home = locate_void_packages(None, Some(home_dir), &|p| {
            p == Path::new("/home/alice/dev/void-packages")
        })
        .unwrap();
        assert_eq!(found_home, PathBuf::from("/home/alice/dev/void-packages"));

        let missing = locate_void_packages(Some(env_dir), Some(home_dir), &|_| false).unwrap_err();
        assert_eq!(missing[0], PathBuf::from("/custom/vp"));
        assert_eq!(missing[1], PathBuf::from("/home/alice/void-packages"));
        assert!(missing.contains(&PathBuf::from("/opt/void-packages")));
    }

    #[test]
    fn template_and_conf_detection() {
        let chrome_tpl = r#"
# Template file for 'google-chrome'
pkgname=google-chrome
version=131.0.6778.85
revision=1
repository=nonfree
restricted=yes
"#;
        assert!(is_template_restricted(chrome_tpl));
        assert!(template_has_nonfree_repo(chrome_tpl));

        let commented_tpl = "# restricted=yes\n# repository=nonfree\npkgname=foo\n";
        assert!(!is_template_restricted(commented_tpl));
        assert!(!template_has_nonfree_repo(commented_tpl));

        assert!(conf_allows_restricted("XBPS_ALLOW_RESTRICTED=yes\n"));
        assert!(conf_allows_restricted("XBPS_ALLOW_RESTRICTED=\"yes\"\n"));
        assert!(!conf_allows_restricted("# XBPS_ALLOW_RESTRICTED=yes\n"));
    }
}

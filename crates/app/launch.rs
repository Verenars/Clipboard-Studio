//! Launch policy is decided before opening storage or acquiring any shortcut.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Mode {
    Normal,
    EnableDirect,
    Demo,
    Idle,
    Receiver { wait: bool },
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Check {
    Access,
    Capture,
    Ui,
}

#[derive(Debug)]
pub struct Launch {
    pub mode: Mode,
    pub check: Option<Check>,
    pub show: bool,
    pub request_access: bool,
}

impl Mode {
    /// Whether the user's archive, shortcut and pasteboard are in use. Demos
    /// and checks run from a terminal and must never wait for a dialog.
    pub(crate) fn is_production(self) -> bool {
        matches!(self, Self::Normal | Self::EnableDirect)
    }
}

impl Launch {
    pub fn parse(args: impl Iterator<Item = impl AsRef<std::ffi::OsStr>>) -> Self {
        let mut result = Self {
            mode: Mode::Normal,
            check: None,
            show: false,
            request_access: false,
        };
        let mut wait = false;
        for flag in args {
            match flag.as_ref().to_str() {
                Some("--check-access") => result.check = Some(Check::Access),
                Some("--check-capture") if result.check != Some(Check::Access) => {
                    result.check = Some(Check::Capture)
                }
                Some("--check-ui") if result.check.is_none() => result.check = Some(Check::Ui),
                Some("--check-idle") => result.mode = Mode::Idle,
                Some("--demo") if result.mode != Mode::Idle => result.mode = Mode::Demo,
                Some("--test-click") if !matches!(result.mode, Mode::Demo | Mode::Idle) => {
                    result.mode = Mode::Receiver { wait: false }
                }
                Some("--wait-shortcut") => wait = true,
                Some("--enable-direct") if result.mode == Mode::Normal => {
                    result.mode = Mode::EnableDirect
                }
                Some("--show") => result.show = true,
                Some("--request-access") => result.request_access = true,
                _ => {}
            }
        }
        if result.check.is_some() {
            result.mode = Mode::Demo;
        } else if matches!(result.mode, Mode::Receiver { .. }) {
            result.mode = Mode::Receiver { wait };
        }
        result.request_access &= result.mode.is_production();
        result
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn checks_never_open_production_or_prompt() {
        for arg in ["--check-access", "--check-ui", "--check-capture", "--demo"] {
            for flags in [[arg, "--enable-direct"], ["--enable-direct", arg]] {
                let launch = Launch::parse(
                    flags
                        .into_iter()
                        .chain(["--request-access", "--test-click"]),
                );
                assert_eq!(launch.mode, Mode::Demo);
                assert!(!launch.mode.is_production() && !launch.request_access);
            }
        }
    }

    #[test]
    fn isolated_and_receiver_modes_are_independent_of_argument_order() {
        let launch = Launch::parse(["--wait-shortcut", "--test-click"].into_iter());
        assert_eq!(launch.mode, Mode::Receiver { wait: true });
        let launch =
            Launch::parse(["--show", "--check-idle", "--enable-direct", "--demo"].into_iter());
        assert_eq!(launch.mode, Mode::Idle);
    }
}

use serde::Serialize;

/// The operating system whose conditional instructions a plan renders.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum TargetOs {
    Windows,
    Linux,
    Macos,
    Other,
}

impl Default for TargetOs {
    fn default() -> Self {
        Self::current()
    }
}

impl TargetOs {
    /// Return the operating system targeted by this compiled catsnack binary.
    pub const fn current() -> Self {
        if cfg!(target_os = "windows") {
            Self::Windows
        } else if cfg!(target_os = "linux") {
            Self::Linux
        } else if cfg!(target_os = "macos") {
            Self::Macos
        } else {
            Self::Other
        }
    }

    pub(crate) const fn defines(self) -> OsDefines {
        OsDefines {
            windows: matches!(self, Self::Windows),
            linux: matches!(self, Self::Linux),
            macos: matches!(self, Self::Macos),
        }
    }
}

#[derive(Clone, Copy, Debug, Serialize)]
pub(crate) struct OsDefines {
    windows: bool,
    linux: bool,
    macos: bool,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn current_matches_the_compiled_target() {
        #[cfg(target_os = "windows")]
        assert_eq!(TargetOs::current(), TargetOs::Windows);
        #[cfg(target_os = "linux")]
        assert_eq!(TargetOs::current(), TargetOs::Linux);
        #[cfg(target_os = "macos")]
        assert_eq!(TargetOs::current(), TargetOs::Macos);
        #[cfg(not(any(target_os = "windows", target_os = "linux", target_os = "macos")))]
        assert_eq!(TargetOs::current(), TargetOs::Other);

        assert_eq!(TargetOs::default(), TargetOs::current());
    }
}

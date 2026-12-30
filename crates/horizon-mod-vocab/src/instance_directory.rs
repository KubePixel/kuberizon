//! Lossless host directory values available during registration.

/// The game's instance directory, captured before registration begins.
///
/// This is a path value, not filesystem authority. Wasm receives the same data
/// as native mods, including the host's encoding; it gains no filesystem access.
/// Never interpret Unix bytes as UTF-8 or discard unpaired Windows surrogates.
#[derive(Clone, Debug, PartialEq, Eq, horizon_mod_api_macros::Wire)]
#[non_exhaustive]
pub enum InstanceDirectory {
    /// A Unix path, preserving every byte, including non-UTF-8 names.
    Unix(Vec<u8>),
    /// A Windows path as UTF-16 code units, preserving unpaired surrogates.
    Windows(Vec<u16>),
}

impl InstanceDirectory {
    /// The directory as a path of this mod's own system, unchanged; None for the other system's,
    /// and in a wasm guest.
    pub fn to_path(&self) -> Option<std::path::PathBuf> {
        match self {
            #[cfg(unix)]
            Self::Unix(bytes) => {
                use std::os::unix::ffi::OsStrExt;
                Some(std::ffi::OsStr::from_bytes(bytes).into())
            }
            #[cfg(windows)]
            Self::Windows(units) => {
                use std::os::windows::ffi::OsStringExt;
                Some(std::ffi::OsString::from_wide(units).into())
            }
            _ => None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::wire::{Reader, Writer};

    #[test]
    fn directory_wire_preserves_non_unicode_host_paths() {
        for directory in [
            InstanceDirectory::Unix(vec![b'/', 0xff, 0x80]),
            InstanceDirectory::Windows(vec![b'C' as u16, 58, 92, 0xd800, 0xffff]),
        ] {
            let mut output = Writer::new();
            output.put(&directory);
            let mut input = Reader::new(output.bytes());
            let decoded: InstanceDirectory = input.take().unwrap();
            assert_eq!(decoded, directory);
        }
    }

    #[test]
    fn a_directory_is_a_path_of_its_own_system_only() {
        let unix = InstanceDirectory::Unix(b"games/horizon".to_vec()).to_path();
        let windows = InstanceDirectory::Windows("games/horizon".encode_utf16().collect());
        let path = Some(std::path::PathBuf::from("games/horizon"));
        assert_eq!(unix, path.clone().filter(|_| cfg!(unix)));
        assert_eq!(windows.to_path(), path.filter(|_| cfg!(windows)));
    }
}

//! Proving the player's identity to a mod's own service through the session service.

/// How the calling mod's last [`prove_identity`](crate::ClientHost) call went. It carries no
/// text of the service's, so nothing of the account can come back in it.
// no wire: only native mods may vouch for the player.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum IdentityProof {
    /// The session service has not answered yet.
    Pending,
    /// The session service took the hash: the service that made it may now ask `hasJoined`.
    Accepted,
    /// The session service refused the account (an expired session, a ban, multiplayer off).
    Refused,
    /// The session service did not answer or asked to wait; a later call may do.
    Unavailable,
    /// No Microsoft account is signed in: nothing was sent.
    NoAccount,
}

/// Why `prove_identity` sent nothing.
// no wire: only native mods may vouch for the player.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum IdentityProofError {
    /// The text is not a server hash: lowercase hexadecimal digits, 1 to 40 of them after an
    /// optional leading minus.
    BadHash,
    /// The mod's last call is still pending.
    Busy,
    /// Less than 10 seconds went by since the mod's last call.
    TooSoon,
    /// No mod is calling: the call was made outside a mod's hook, on a thread of its own.
    NoCallingMod,
}

impl std::fmt::Display for IdentityProofError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(match self {
            Self::BadHash => "not a server hash",
            Self::Busy => "the last call is still pending",
            Self::TooSoon => "called again within 10 seconds",
            Self::NoCallingMod => "no mod is calling",
        })
    }
}

impl std::error::Error for IdentityProofError {}

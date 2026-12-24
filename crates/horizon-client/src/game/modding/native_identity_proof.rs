//! `prove_identity`: a mod asks the engine to tell the session service that the player joins the
//! "server" whose hash the mod's own web service made (`MinecraftSessionService.joinServer`).
//! The access token stays in `auth`: a mod gives a hash and reads one word back.
use super::Game;
use horizon_client::auth::{self, AuthSession, JoinError};
use mod_api::{IdentityProof, IdentityProofError};
use std::{
    collections::HashMap,
    sync::{Arc, Mutex, PoisonError},
    time::{Duration, Instant},
};

/// The least time between two calls of one mod.
const INTERVAL: Duration = Duration::from_secs(10);

type Join = fn(&AuthSession, &str) -> Result<(), JoinError>;

/// Each mod's last call.
// no wire: the window's own bookkeeping.
pub(super) struct IdentityProofs {
    calls: HashMap<&'static str, (Instant, Arc<Mutex<IdentityProof>>)>,
    /// `auth::join_server`; the tests' own service stands in for it.
    join: Join,
}
impl Default for IdentityProofs {
    fn default() -> Self {
        Self {
            calls: HashMap::new(),
            join: auth::join_server,
        }
    }
}

/// `new BigInteger(digest).toString(16)` of a SHA-1 (`Crypt.digestData`).
fn is_server_hash(text: &str) -> bool {
    let digits = text.strip_prefix('-').unwrap_or(text).as_bytes();
    (1..=40).contains(&digits.len())
        && digits
            .iter()
            .all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f'))
}

fn read(outcome: &Mutex<IdentityProof>) -> IdentityProof {
    *outcome.lock().unwrap_or_else(PoisonError::into_inner)
}

impl IdentityProofs {
    fn start(
        &mut self,
        owner: &'static str,
        account: Option<Arc<AuthSession>>,
        hash: &str,
        now: Instant,
    ) -> Result<(), IdentityProofError> {
        if !is_server_hash(hash) {
            return Err(IdentityProofError::BadHash);
        }
        if let Some((last, outcome)) = self.calls.get(owner) {
            if read(outcome) == IdentityProof::Pending {
                return Err(IdentityProofError::Busy);
            }
            if now.saturating_duration_since(*last) < INTERVAL {
                return Err(IdentityProofError::TooSoon);
            }
        }
        let first = match account {
            Some(_) => IdentityProof::Pending,
            None => IdentityProof::NoAccount,
        };
        let outcome = Arc::new(Mutex::new(first));
        self.calls.insert(owner, (now, Arc::clone(&outcome)));
        let Some(account) = account else {
            log::info!("Mod {owner} asked to prove the player's identity: no account signed in");
            return Ok(());
        };
        log::info!("Mod {owner} proves the player's identity through the session service");
        let (join, hash, answer) = (self.join, hash.to_owned(), Arc::clone(&outcome));
        let started = std::thread::Builder::new()
            .name("Identity proof".into())
            .spawn(move || {
                let word = match join(&account, &hash) {
                    Ok(()) => IdentityProof::Accepted,
                    Err(JoinError::Unavailable | JoinError::RateLimited(_)) => {
                        IdentityProof::Unavailable
                    }
                    Err(_) => IdentityProof::Refused,
                };
                *answer.lock().unwrap_or_else(PoisonError::into_inner) = word;
            });
        if started.is_err() {
            *outcome.lock().unwrap_or_else(PoisonError::into_inner) = IdentityProof::Unavailable;
        }
        Ok(())
    }
}

impl Game<'_> {
    /// `ClientHost::prove_identity`, for this window's own account.
    pub(super) fn prove_identity(&mut self, server_hash: &str) -> Result<(), IdentityProofError> {
        let owner = mod_api::content::crash::current_native_mod()
            .ok_or(IdentityProofError::NoCallingMod)?;
        let account = self.auth();
        self.identity_proofs
            .start(owner, account, server_hash, Instant::now())
    }
    /// `ClientHost::identity_proof`.
    pub(super) fn identity_proof(&self) -> Option<IdentityProof> {
        let owner = mod_api::content::crash::current_native_mod()?;
        let (_, outcome) = self.identity_proofs.calls.get(owner)?;
        Some(read(outcome))
    }
}

/// Every test talks to a service of its own on this PC, with a made-up account: the default join
/// is never reached.
#[cfg(test)]
mod tests {
    use super::*;
    use mod_api::{ClientHost, Hooks, ModEntry};
    use std::{
        io::{Read, Write},
        net::TcpListener,
    };

    const TOKEN: &str = "made-up-token-0123456789";
    const HASH: &str = "-7c9d5b0044c130109a5d7b5fb5c317c02b4e28c1";

    fn account() -> Arc<AuthSession> {
        Arc::new(AuthSession::new("Steve", 0x2a, TOKEN))
    }

    /// Answers one request with `status` and `body` once `go` says so: the request it got.
    fn service(
        status: &'static str,
        body: &'static str,
    ) -> (
        String,
        std::sync::mpsc::Sender<()>,
        std::thread::JoinHandle<String>,
    ) {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let url = format!("http://{}/join", listener.local_addr().unwrap());
        let (go, wait) = std::sync::mpsc::channel();
        let thread = std::thread::spawn(move || {
            let (mut stream, _) = listener.accept().unwrap();
            let (mut request, mut buffer) = (Vec::new(), [0; 1024]);
            loop {
                let n = stream.read(&mut buffer).unwrap();
                request.extend_from_slice(&buffer[..n]);
                if n == 0 || request.ends_with(b"}") {
                    break;
                }
            }
            wait.recv().unwrap();
            let length = body.len();
            write!(
                stream,
                "HTTP/1.1 {status}\r\nContent-Length: {length}\r\nConnection: close\r\n\r\n{body}"
            )
            .unwrap();
            String::from_utf8(request).unwrap()
        });
        (url, go, thread)
    }

    static SERVICE: Mutex<String> = Mutex::new(String::new());
    fn join_here(session: &AuthSession, hash: &str) -> Result<(), JoinError> {
        let url = SERVICE.lock().unwrap().clone();
        assert!(url.starts_with("http://127.0.0.1:"));
        auth::join_at(&url, session, hash)
    }

    fn settled(read: impl Fn() -> IdentityProof) -> IdentityProof {
        let end = Instant::now() + Duration::from_secs(20);
        while read() == IdentityProof::Pending && Instant::now() < end {
            std::thread::sleep(Duration::from_millis(5));
        }
        read()
    }

    #[test]
    fn only_a_server_hash_goes_in_the_request() {
        // Mojang's published examples for "Notch", "jeb_" and "simon".
        for hash in [
            "4ed1f46bbe04bc756bcb17c0c7ce3e4632f06a48",
            HASH,
            "88e16a1019277b15d58faf0541e11910eb756f6",
        ] {
            assert!(is_server_hash(hash), "{hash}");
        }
        let long = "a".repeat(41);
        for text in [
            "", "-", "--1", "xyz", "4ED1", "1 2", "ab\"", "é", "1-", &long,
        ] {
            assert!(!is_server_hash(text), "{text:?}");
        }
        assert!(is_server_hash(&format!("-{}", "a".repeat(40))));
        assert!(!is_server_hash(&format!("-{long}")));
    }

    /// The whole call through a mod's `ClientHost`: pending while the service thinks, one call at
    /// a time and per interval, and the token in the request body only.
    #[test]
    #[ignore = "daily"]
    fn a_mod_proves_the_players_identity_without_seeing_the_token() {
        type Said = Arc<Mutex<Vec<String>>>;
        struct Prover(Said, Mutex<&'static str>);
        #[mod_api::__subscriptions]
        impl Hooks for Prover {
            fn client_tick_pre(
                &self,
                host: &mut dyn ClientHost,
                _: &mut mod_api::ClientTickPreEvent,
            ) {
                let asked = host.prove_identity(*self.1.lock().unwrap());
                let line = format!("{asked:?} {:?}", host.identity_proof());
                self.0.lock().unwrap().push(line);
            }
        }
        let said = Said::default();
        let prover = Prover(Arc::clone(&said), Mutex::new(HASH));
        let mods = vec![ModEntry::new("prover", Box::new(prover))];
        mod_platform::testing::with_mods(mods.into(), || {
            super::super::native_entity_refs::tests::with_client_game(|game| {
                game.identity_proofs.join = join_here;
                // A window of its own account: never this PC's.
                game.options.split_guest = true;
                game.split_auth = None;
                let tick = |game: &mut Game<'_>| {
                    game.native_client_tick_pre();
                    std::mem::take(&mut *said.lock().unwrap()).concat()
                };
                assert_eq!(tick(game), "Ok(()) Some(NoAccount)");
                assert_eq!(tick(game), "Err(TooSoon) Some(NoAccount)");

                let (url, go, thread) = service("204 No Content", "");
                *SERVICE.lock().unwrap() = url;
                game.split_auth = Some(account());
                game.identity_proofs.calls.clear();
                assert_eq!(tick(game), "Ok(()) Some(Pending)");
                assert_eq!(tick(game), "Err(Busy) Some(Pending)");
                go.send(()).unwrap();
                let request = thread.join().unwrap();
                let proofs = &game.identity_proofs.calls["prover"].1;
                assert_eq!(settled(|| super::read(proofs)), IdentityProof::Accepted);
                assert_eq!(tick(game), "Err(TooSoon) Some(Accepted)");
                let (head, body) = request.split_once("\r\n\r\n").unwrap();
                assert!(
                    head.starts_with("POST /join ") && !head.contains(TOKEN),
                    "{head}"
                );
                let body: serde_json::Value = serde_json::from_str(body).unwrap();
                assert_eq!(
                    body,
                    serde_json::json!({
                        "accessToken": TOKEN,
                        "selectedProfile": "0000000000000000000000000000002a",
                        "serverId": HASH,
                    })
                );
                assert_eq!(game.identity_proof(), None, "no mod is calling");
                assert_eq!(
                    game.prove_identity(HASH),
                    Err(IdentityProofError::NoCallingMod)
                );
            });
        });

        // A refusal, whose text even repeats the token, comes back as one word; the interval is
        // each mod's own.
        let body =
            r#"{"error":"ForbiddenOperationException","errorMessage":"made-up-token-0123456789"}"#;
        let mut proofs = IdentityProofs {
            join: join_here,
            ..Default::default()
        };
        let now = Instant::now();
        for (owner, status, body, expected) in [
            ("a", "403 Forbidden", body, IdentityProof::Refused),
            (
                "b",
                "429 Too Many Requests",
                "{}",
                IdentityProof::Unavailable,
            ),
        ] {
            let (url, go, thread) = service(status, body);
            *SERVICE.lock().unwrap() = url;
            go.send(()).unwrap();
            proofs.start(owner, Some(account()), HASH, now).unwrap();
            thread.join().unwrap();
            let answer = settled(|| read(&proofs.calls[owner].1));
            assert_eq!(answer, expected);
            assert!(!format!("{answer:?}").contains(TOKEN));
        }
        let early = now + INTERVAL - Duration::from_millis(1);
        let again = |proofs: &mut IdentityProofs, at| proofs.start("a", None, HASH, at);
        assert_eq!(again(&mut proofs, early), Err(IdentityProofError::TooSoon));
        assert_eq!(again(&mut proofs, now + INTERVAL), Ok(()));
    }
}

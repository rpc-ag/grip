use aes_gcm::aead::{Aead, Payload};
use aes_gcm::{Aes256Gcm, KeyInit, Nonce};
use axum::body::Bytes;
use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use base64::Engine;
use rand::rngs::OsRng;
use rand::RngCore;
use sha2::{Digest, Sha256};
use std::collections::{HashMap, HashSet};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, RwLock};
use std::time::{Duration, SystemTime};
use tokio::sync::{broadcast, mpsc};
use ulid::Ulid;

pub const DEFAULT_SHARE_TTL_SECS: u64 = 3_600;
pub const MAX_SHARE_TTL_SECS: u64 = 86_400;
pub const SHARE_FRAME_CAPACITY: usize = 64;
pub const SHARE_AGENT_CHANNEL_CAPACITY: usize = 64;

#[derive(Clone)]
pub struct SshShareRegistry {
    shares: Arc<RwLock<HashMap<String, Arc<SshShare>>>>,
}

pub struct SshShare {
    pub id: String,
    pub owner_id: String,
    pub expires_at: SystemTime,
    pub require_approval: bool,
    pub read_only: bool,
    agent_token_hash: [u8; 32],
    revoked: AtomicBool,
    join_tokens: Mutex<HashSet<[u8; 32]>>,
    participants: Mutex<HashMap<[u8; 32], ParticipantSession>>,
    active_driver: Mutex<Option<[u8; 32]>>,
    agent_sender: tokio::sync::Mutex<Option<mpsc::Sender<Bytes>>>,
    from_agent: broadcast::Sender<Bytes>,
}

#[derive(Clone, Debug)]
pub struct ParticipantSession {
    pub id: String,
    pub read_only: bool,
    pub approved: bool,
    pub connected: bool,
}

#[derive(Debug)]
pub struct CreatedSshShare {
    pub id: String,
    pub agent_token: String,
    pub join_token: String,
    pub expires_at: SystemTime,
}

#[derive(Debug, thiserror::Error)]
pub enum SshShareError {
    #[error("share not found")]
    NotFound,
    #[error("share is expired")]
    Expired,
    #[error("share belongs to another owner")]
    NotOwner,
    #[error("invalid share credential")]
    InvalidCredential,
    #[error("agent is already connected")]
    AgentAlreadyConnected,
    #[error("agent is not connected")]
    AgentDisconnected,
    #[error("session state is unavailable")]
    StateUnavailable,
}

impl SshShareRegistry {
    pub fn new() -> Self {
        Self {
            shares: Arc::new(RwLock::new(HashMap::new())),
        }
    }

    pub fn create(
        &self,
        owner_id: impl Into<String>,
        ttl: Duration,
        require_approval: bool,
        read_only: bool,
    ) -> Result<CreatedSshShare, SshShareError> {
        if ttl.is_zero() || ttl.as_secs() > MAX_SHARE_TTL_SECS {
            return Err(SshShareError::StateUnavailable);
        }
        let id = Ulid::new().to_string().to_ascii_lowercase();
        let owner_id = owner_id.into();
        let agent_token = random_token();
        let join_token = random_token();
        let expires_at = SystemTime::now()
            .checked_add(ttl)
            .ok_or(SshShareError::StateUnavailable)?;
        let (from_agent, _) = broadcast::channel(SHARE_FRAME_CAPACITY);
        let share = Arc::new(SshShare {
            id: id.clone(),
            owner_id,
            expires_at,
            require_approval,
            read_only,
            agent_token_hash: hash_token(&agent_token),
            revoked: AtomicBool::new(false),
            join_tokens: Mutex::new(HashSet::from([hash_token(&join_token)])),
            participants: Mutex::new(HashMap::new()),
            active_driver: Mutex::new(None),
            agent_sender: tokio::sync::Mutex::new(None),
            from_agent,
        });

        self.shares
            .write()
            .map_err(|_| SshShareError::StateUnavailable)?
            .insert(id.clone(), share);

        Ok(CreatedSshShare {
            id,
            agent_token,
            join_token,
            expires_at,
        })
    }

    pub fn get(&self, id: &str) -> Result<Arc<SshShare>, SshShareError> {
        let share = self
            .shares
            .read()
            .map_err(|_| SshShareError::StateUnavailable)?
            .get(id)
            .cloned()
            .ok_or(SshShareError::NotFound)?;
        share.ensure_live()?;
        Ok(share)
    }

    pub fn list_owner(&self, owner_id: &str) -> Result<Vec<Arc<SshShare>>, SshShareError> {
        let shares = self
            .shares
            .read()
            .map_err(|_| SshShareError::StateUnavailable)?;
        let mut owned = shares
            .values()
            .filter(|share| {
                share.owner_id == owner_id
                    && !share.revoked.load(Ordering::Acquire)
                    && SystemTime::now() < share.expires_at
            })
            .cloned()
            .collect::<Vec<_>>();
        owned.sort_by(|left, right| left.id.cmp(&right.id));
        Ok(owned)
    }

    pub fn remove(&self, id: &str, owner_id: &str) -> Result<(), SshShareError> {
        let mut shares = self
            .shares
            .write()
            .map_err(|_| SshShareError::StateUnavailable)?;
        let share = shares.get(id).ok_or(SshShareError::NotFound)?;
        share.ensure_live()?;
        if share.owner_id != owner_id {
            return Err(SshShareError::NotOwner);
        }
        share.revoke();
        shares.remove(id);
        Ok(())
    }
}

impl Default for SshShareRegistry {
    fn default() -> Self {
        Self::new()
    }
}

impl SshShare {
    pub fn ensure_live(&self) -> Result<(), SshShareError> {
        if self.revoked.load(Ordering::Acquire) || SystemTime::now() >= self.expires_at {
            return Err(SshShareError::Expired);
        }
        Ok(())
    }

    fn revoke(&self) {
        self.revoked.store(true, Ordering::Release);
    }

    pub fn verify_owner(&self, owner_id: &str) -> Result<(), SshShareError> {
        self.ensure_live()?;
        if self.owner_id != owner_id {
            return Err(SshShareError::NotOwner);
        }
        Ok(())
    }

    pub fn verify_agent_token(&self, token: &str) -> Result<(), SshShareError> {
        self.ensure_live()?;
        let candidate = hash_token(token);
        if candidate == self.agent_token_hash {
            Ok(())
        } else {
            Err(SshShareError::InvalidCredential)
        }
    }

    pub fn mint_join_token(&self, owner_id: &str) -> Result<String, SshShareError> {
        self.ensure_live()?;
        self.verify_owner(owner_id)?;
        let token = random_token();
        self.join_tokens
            .lock()
            .map_err(|_| SshShareError::StateUnavailable)?
            .insert(hash_token(&token));
        Ok(token)
    }

    pub fn consume_join_token(
        &self,
        token: &str,
        session_cookie: &str,
    ) -> Result<ParticipantSession, SshShareError> {
        self.ensure_live()?;
        let token_hash = hash_token(token);
        let mut join_tokens = self
            .join_tokens
            .lock()
            .map_err(|_| SshShareError::StateUnavailable)?;
        if !join_tokens.remove(&token_hash) {
            return Err(SshShareError::InvalidCredential);
        }
        drop(join_tokens);

        let participant = ParticipantSession {
            id: Ulid::new().to_string().to_ascii_lowercase(),
            read_only: self.read_only,
            approved: !self.require_approval,
            connected: false,
        };
        self.participants
            .lock()
            .map_err(|_| SshShareError::StateUnavailable)?
            .insert(hash_token(session_cookie), participant.clone());
        Ok(participant)
    }

    pub fn participant_for_cookie(
        &self,
        session_cookie: &str,
    ) -> Result<ParticipantSession, SshShareError> {
        self.ensure_live()?;
        let cookie_hash = hash_token(session_cookie);
        let mut participant = self
            .participants
            .lock()
            .map_err(|_| SshShareError::StateUnavailable)?
            .get(&cookie_hash)
            .cloned()
            .ok_or(SshShareError::InvalidCredential)?;
        if self
            .active_driver
            .lock()
            .map_err(|_| SshShareError::StateUnavailable)?
            .as_ref()
            .is_some_and(|driver| driver != &cookie_hash)
        {
            participant.read_only = true;
        }
        Ok(participant)
    }

    pub fn attach_participant(
        &self,
        session_cookie: &str,
    ) -> Result<ParticipantSession, SshShareError> {
        self.ensure_live()?;
        let mut participants = self
            .participants
            .lock()
            .map_err(|_| SshShareError::StateUnavailable)?;
        let participant = participants
            .get_mut(&hash_token(session_cookie))
            .ok_or(SshShareError::InvalidCredential)?;
        participant.connected = true;
        let mut effective = participant.clone();
        let cookie_hash = hash_token(session_cookie);
        let mut driver = self
            .active_driver
            .lock()
            .map_err(|_| SshShareError::StateUnavailable)?;
        if driver.is_none() && !participant.read_only {
            *driver = Some(cookie_hash);
        }
        if driver.as_ref().is_some_and(|active| active != &cookie_hash) {
            effective.read_only = true;
        }
        Ok(effective)
    }

    pub fn detach_participant(&self, session_cookie: &str) {
        if let Ok(mut participants) = self.participants.lock() {
            if let Some(participant) = participants.get_mut(&hash_token(session_cookie)) {
                participant.connected = false;
            }
        }
    }

    pub fn approve_participant(
        &self,
        owner_id: &str,
        participant_id: &str,
    ) -> Result<(), SshShareError> {
        self.verify_owner(owner_id)?;
        let mut participants = self
            .participants
            .lock()
            .map_err(|_| SshShareError::StateUnavailable)?;
        let participant = participants
            .values_mut()
            .find(|participant| participant.id == participant_id)
            .ok_or(SshShareError::NotFound)?;
        participant.approved = true;
        Ok(())
    }

    pub async fn attach_agent(&self) -> Result<mpsc::Receiver<Bytes>, SshShareError> {
        self.ensure_live()?;
        let mut agent_sender = self.agent_sender.lock().await;
        if agent_sender.is_some() {
            return Err(SshShareError::AgentAlreadyConnected);
        }
        let (sender, receiver) = mpsc::channel(SHARE_AGENT_CHANNEL_CAPACITY);
        *agent_sender = Some(sender);
        Ok(receiver)
    }

    pub async fn detach_agent(&self) {
        *self.agent_sender.lock().await = None;
    }

    pub async fn send_to_agent(&self, frame: Bytes) -> Result<(), SshShareError> {
        self.ensure_live()?;
        let sender = self
            .agent_sender
            .lock()
            .await
            .clone()
            .ok_or(SshShareError::AgentDisconnected)?;
        sender
            .send(frame)
            .await
            .map_err(|_| SshShareError::AgentDisconnected)
    }

    pub fn send_to_participants(&self, frame: Bytes) -> Result<(), SshShareError> {
        self.ensure_live()?;
        // No connected browser is normal while the owner is setting up the
        // PTY or a viewer is reconnecting; the local ring buffer is the source
        // for replay in that state.
        let _ = self.from_agent.send(frame);
        Ok(())
    }

    pub fn subscribe_to_agent(&self) -> broadcast::Receiver<Bytes> {
        self.from_agent.subscribe()
    }

    pub fn approved_participant_count(&self) -> Result<usize, SshShareError> {
        self.participants
            .lock()
            .map_err(|_| SshShareError::StateUnavailable)
            .map(|participants| participants.values().filter(|value| value.approved).count())
    }

    pub fn participants_snapshot(&self) -> Result<Vec<ParticipantSession>, SshShareError> {
        let participants = self
            .participants
            .lock()
            .map_err(|_| SshShareError::StateUnavailable)?;
        let active_driver = self
            .active_driver
            .lock()
            .map_err(|_| SshShareError::StateUnavailable)?;
        let mut snapshot = participants
            .iter()
            .map(|(cookie_hash, participant)| {
                let mut participant = participant.clone();
                if active_driver
                    .as_ref()
                    .is_some_and(|driver| driver != cookie_hash)
                {
                    participant.read_only = true;
                }
                participant
            })
            .collect::<Vec<_>>();
        snapshot.sort_by(|left, right| left.id.cmp(&right.id));
        Ok(snapshot)
    }

    pub async fn agent_connected(&self) -> bool {
        self.agent_sender.lock().await.is_some()
    }

    pub fn revoke_participant(
        &self,
        owner_id: &str,
        participant_id: &str,
    ) -> Result<(), SshShareError> {
        self.verify_owner(owner_id)?;
        self.participants
            .lock()
            .map_err(|_| SshShareError::StateUnavailable)?
            .retain(|_, participant| participant.id != participant_id);
        Ok(())
    }
}

pub fn random_token() -> String {
    let mut token = [0u8; 32];
    OsRng.fill_bytes(&mut token);
    URL_SAFE_NO_PAD.encode(token)
}

pub fn hash_token(token: &str) -> [u8; 32] {
    Sha256::digest(token.as_bytes()).into()
}

const FRAME_HEADER_BYTES: usize = 11;
const FRAME_VERSION: u8 = 1;
pub const FRAME_TERMINAL: u8 = 0x01;
pub const FRAME_RESIZE: u8 = 0x02;
pub const FRAME_CONTROL: u8 = 0x03;
pub const FRAME_PING: u8 = 0x04;
pub const FRAME_CREDIT: u8 = 0x05;
pub const FRAME_REPLAY: u8 = 0x06;

pub struct SessionCipher {
    cipher: Aes256Gcm,
    share_id: Vec<u8>,
    send_direction: u8,
    receive_direction: u8,
    send_sequence: u64,
    receive_sequence: u64,
}

#[derive(Debug, thiserror::Error)]
pub enum SessionCipherError {
    #[error("invalid session key")]
    InvalidKey,
    #[error("invalid or replayed session frame")]
    InvalidFrame,
    #[error("session frame authentication failed")]
    AuthenticationFailed,
    #[error("session sequence exhausted")]
    SequenceExhausted,
}

impl SessionCipher {
    pub fn new(
        key: &[u8; 32],
        share_id: impl Into<String>,
        send_direction: u8,
        receive_direction: u8,
    ) -> Result<Self, SessionCipherError> {
        let cipher = Aes256Gcm::new_from_slice(key).map_err(|_| SessionCipherError::InvalidKey)?;
        Ok(Self {
            cipher,
            share_id: share_id.into().into_bytes(),
            send_direction,
            receive_direction,
            send_sequence: 0,
            receive_sequence: 0,
        })
    }

    pub fn encrypt(
        &mut self,
        frame_type: u8,
        plaintext: &[u8],
    ) -> Result<Bytes, SessionCipherError> {
        let sequence = self.send_sequence;
        self.send_sequence = self
            .send_sequence
            .checked_add(1)
            .ok_or(SessionCipherError::SequenceExhausted)?;
        let sequence_bytes = sequence.to_be_bytes();
        let header = [FRAME_VERSION, self.send_direction, frame_type];
        let aad = self.additional_data(&header, &sequence_bytes);
        let nonce = nonce(self.send_direction, sequence);
        let encrypted = self
            .cipher
            .encrypt(
                Nonce::from_slice(&nonce),
                Payload {
                    msg: plaintext,
                    aad: &aad,
                },
            )
            .map_err(|_| SessionCipherError::AuthenticationFailed)?;

        let mut frame = Vec::with_capacity(FRAME_HEADER_BYTES + encrypted.len());
        frame.extend_from_slice(&header);
        frame.extend_from_slice(&sequence_bytes);
        frame.extend_from_slice(&encrypted);
        Ok(Bytes::from(frame))
    }

    pub fn decrypt(&mut self, frame: &[u8]) -> Result<(u8, Vec<u8>), SessionCipherError> {
        if frame.len() < FRAME_HEADER_BYTES + 16 || frame[0] != FRAME_VERSION {
            return Err(SessionCipherError::InvalidFrame);
        }
        let direction = frame[1];
        let frame_type = frame[2];
        if direction != self.receive_direction {
            return Err(SessionCipherError::InvalidFrame);
        }
        let sequence_bytes: [u8; 8] = frame[3..FRAME_HEADER_BYTES]
            .try_into()
            .map_err(|_| SessionCipherError::InvalidFrame)?;
        let sequence = u64::from_be_bytes(sequence_bytes);
        if sequence != self.receive_sequence {
            return Err(SessionCipherError::InvalidFrame);
        }
        self.receive_sequence = self
            .receive_sequence
            .checked_add(1)
            .ok_or(SessionCipherError::SequenceExhausted)?;

        let header = [frame[0], direction, frame_type];
        let aad = self.additional_data(&header, &sequence_bytes);
        let nonce = nonce(direction, sequence);
        let plaintext = self
            .cipher
            .decrypt(
                Nonce::from_slice(&nonce),
                Payload {
                    msg: &frame[FRAME_HEADER_BYTES..],
                    aad: &aad,
                },
            )
            .map_err(|_| SessionCipherError::AuthenticationFailed)?;
        Ok((frame_type, plaintext))
    }

    fn additional_data(&self, header: &[u8; 3], sequence: &[u8; 8]) -> Vec<u8> {
        let mut aad = Vec::with_capacity(self.share_id.len() + header.len() + sequence.len());
        aad.extend_from_slice(&self.share_id);
        aad.extend_from_slice(header);
        aad.extend_from_slice(sequence);
        aad
    }
}

fn nonce(direction: u8, sequence: u64) -> [u8; 12] {
    let mut nonce = [0u8; 12];
    nonce[3] = direction;
    nonce[4..].copy_from_slice(&sequence.to_be_bytes());
    nonce
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn session_cipher_round_trips_and_rejects_replay() {
        let key = [7u8; 32];
        let mut agent = SessionCipher::new(&key, "share-1", 1, 0).unwrap();
        let mut browser = SessionCipher::new(&key, "share-1", 0, 1).unwrap();
        let frame = browser.encrypt(FRAME_TERMINAL, b"pwd\n").unwrap();
        let (frame_type, plaintext) = agent.decrypt(&frame).unwrap();
        assert_eq!(frame_type, FRAME_TERMINAL);
        assert_eq!(plaintext, b"pwd\n");
        assert!(agent.decrypt(&frame).is_err());
    }

    #[test]
    fn session_cipher_binds_frames_to_share_and_header() {
        let key = [9u8; 32];
        let mut sender = SessionCipher::new(&key, "share-a", 0, 1).unwrap();
        let mut other_share = SessionCipher::new(&key, "share-b", 1, 0).unwrap();
        let frame = sender.encrypt(FRAME_TERMINAL, b"x").unwrap();
        assert!(other_share.decrypt(&frame).is_err());
    }
}

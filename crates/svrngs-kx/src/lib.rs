// SPDX-License-Identifier: AGPL-3.0-or-later
//! The phone page's key exchange: ring's rustls provider with the hybrid
//! group X25519MLKEM768 offered first, in Rust alone, so it builds for a
//! browser. A computer offers the same group from aws-lc
//! (svrngs-node guest.rs `crypto_provider`); `tests/interop.rs` holds the
//! two to each other.
//!
//! The wire layout is rustls's own for the group (rustls-0.23.46
//! src/crypto/aws_lc_rs/pq/mod.rs:14-24, `post_quantum_first: true`): the
//! dialer's share is its ML-KEM-768 encapsulation key (1184 bytes) then its
//! X25519 public key (32); the answer is the ML-KEM ciphertext (1088) then
//! the answerer's X25519 public key (32); the secret is the ML-KEM shared
//! secret (32) then the X25519 one (32). The X25519 half is ring's, and both
//! halves draw ring's randomness, which in a browser is
//! `crypto.getRandomValues`.

#![deny(unsafe_code)]

use ml_kem::kem::{Decapsulate, KeyExport};
use ml_kem::ml_kem_768::{Ciphertext, DecapsulationKey, EncapsulationKey};
use ml_kem::{B32, Seed};
use ring::rand::{SecureRandom, SystemRandom};
use rustls::crypto::ring::{default_provider, kx_group::X25519};
use rustls::crypto::{ActiveKeyExchange, CompletedKeyExchange, CryptoProvider, SharedSecret, SupportedKxGroup};
use rustls::{Error, NamedGroup, PeerMisbehaved, ProtocolVersion};
use zeroize::{Zeroize, Zeroizing};

const ENCAP_KEY_LEN: usize = 1184;
const CIPHERTEXT_LEN: usize = 1088;

/// ring's provider with [`X25519MLKEM768`] offered first and ring's own
/// groups after it, so a peer with no hybrid still connects, on X25519.
pub fn provider() -> CryptoProvider {
    let mut provider = default_provider();
    provider.kx_groups.insert(0, X25519MLKEM768);
    provider
}

/// X25519MLKEM768: RustCrypto's ML-KEM-768 beside ring's X25519.
pub static X25519MLKEM768: &dyn SupportedKxGroup = &Hybrid;

#[derive(Debug)]
struct Hybrid;

/// A peer's share refused, traced with which half and why; rustls tells the
/// peer no more than that its share was invalid.
fn refused(why: &'static str) -> Error {
    tracing::debug!(target: "kx", why, "X25519MLKEM768: a peer's share refused");
    Error::PeerMisbehaved(PeerMisbehaved::InvalidKeyShare)
}

/// A `T` of ring's randomness, wiped when dropped.
fn random<T: Default + AsMut<[u8]> + Zeroize>() -> Result<Zeroizing<T>, Error> {
    let mut bytes = Zeroizing::new(T::default());
    let filled = SystemRandom::new().fill(bytes.as_mut());
    filled.map_err(|_| Error::FailedToGetRandomBytes)?;
    Ok(bytes)
}

/// The hybrid's secret: the ML-KEM half, then the X25519 half.
fn joined(post_quantum: Zeroizing<ml_kem::SharedKey>, classical: &SharedSecret) -> SharedSecret {
    SharedSecret::from([post_quantum.as_slice(), classical.secret_bytes()].concat())
}

impl SupportedKxGroup for Hybrid {
    fn start(&self) -> Result<Box<dyn ActiveKeyExchange>, Error> {
        let classical = X25519.start()?;
        let decap = DecapsulationKey::from_seed(*random::<Seed>()?);
        let share = [decap.encapsulation_key().to_bytes().as_slice(), classical.pub_key()].concat();
        Ok(Box::new(Active {
            classical,
            decap,
            share,
        }))
    }

    fn start_and_complete(&self, share: &[u8]) -> Result<CompletedKeyExchange, Error> {
        let halves = share.split_at_checked(ENCAP_KEY_LEN);
        let (encap, classical) = halves.ok_or_else(|| refused("shorter than an ML-KEM-768 encapsulation key"))?;
        // `split_at_checked` made `encap` the key's length; `new` is FIPS 203
        // §7.2's check of a received key.
        let encap = encap.try_into().ok().and_then(|key| EncapsulationKey::new(&key).ok());
        let encap = encap.ok_or_else(|| refused("not a valid ML-KEM-768 encapsulation key"))?;
        // FIPS 203's ML-KEM.Encaps: 32 fresh bytes, then the deterministic
        // step, which ml-kem keeps behind `hazmat` because it trusts them.
        let (ciphertext, secret) = encap.encapsulate_deterministic(&*random::<B32>()?);
        // ring refuses an X25519 share of another length.
        let classical = X25519.start_and_complete(classical)?;
        Ok(CompletedKeyExchange {
            group: self.name(),
            pub_key: [ciphertext.as_slice(), &classical.pub_key].concat(),
            secret: joined(Zeroizing::new(secret), &classical.secret),
        })
    }

    fn name(&self) -> NamedGroup {
        NamedGroup::X25519MLKEM768
    }

    fn usable_for_version(&self, version: ProtocolVersion) -> bool {
        version == ProtocolVersion::TLSv1_3
    }
}

/// A dialer's half-done exchange: its X25519 key, its ML-KEM decapsulation
/// key, wiped when dropped, and the share it sent.
struct Active {
    classical: Box<dyn ActiveKeyExchange>,
    decap: DecapsulationKey,
    share: Vec<u8>,
}

impl ActiveKeyExchange for Active {
    fn complete(self: Box<Self>, answer: &[u8]) -> Result<SharedSecret, Error> {
        let halves = answer.split_at_checked(CIPHERTEXT_LEN);
        let (ciphertext, classical) = halves.ok_or_else(|| refused("shorter than an ML-KEM-768 ciphertext"))?;
        let ciphertext = Ciphertext::try_from(ciphertext).map_err(|_| refused("not an ML-KEM-768 ciphertext"))?;
        let secret = Zeroizing::new(self.decap.decapsulate(&ciphertext));
        Ok(joined(secret, &self.classical.complete(classical)?))
    }

    /// The X25519 half, which rustls offers beside the hybrid share, so a
    /// peer with no hybrid answers it with no second round trip.
    fn hybrid_component(&self) -> Option<(NamedGroup, &[u8])> {
        Some((self.classical.group(), self.classical.pub_key()))
    }

    fn complete_hybrid_component(self: Box<Self>, answer: &[u8]) -> Result<SharedSecret, Error> {
        self.classical.complete(answer)
    }

    fn pub_key(&self) -> &[u8] {
        &self.share
    }

    fn group(&self) -> NamedGroup {
        NamedGroup::X25519MLKEM768
    }
}

//! The page's X25519MLKEM768 against rustls's own, aws-lc's, which a
//! computer offers: one TLS 1.3 handshake in memory, no socket and no clock.
//! An end named "only the hybrid" offers no other group, so a handshake that
//! completes with it used the hybrid; the group each end settled on is
//! asserted too. The plant is the last handshake test: ring alone, which has
//! no hybrid, is refused by an end that takes only the hybrid.

use std::sync::Arc;

use rustls::crypto::{CryptoProvider, SupportedKxGroup, aws_lc_rs, ring};
use rustls::pki_types::{CertificateDer, PrivateKeyDer, ServerName};
use rustls::{ClientConfig, ClientConnection, Error, NamedGroup, PeerIncompatible, PeerMisbehaved};
use rustls::{RootCertStore, ServerConfig, ServerConnection};

/// `of` offering `group` and no other.
fn only(group: &'static dyn SupportedKxGroup, of: CryptoProvider) -> CryptoProvider {
    CryptoProvider {
        kx_groups: vec![group],
        ..of
    }
}

fn aws_lc_only_hybrid() -> CryptoProvider {
    only(aws_lc_rs::kx_group::X25519MLKEM768, aws_lc_rs::default_provider())
}

/// A handshake between `dialer` and `answerer`, each end's bytes handed to
/// the other until both are done: the group each settled on, or the first
/// refusal either made.
fn handshake(dialer: CryptoProvider, answerer: CryptoProvider) -> Result<[Option<NamedGroup>; 2], Error> {
    let cert = rcgen::generate_simple_self_signed(vec!["peer.test".to_string()]).unwrap();
    let der: CertificateDer<'static> = cert.cert.der().clone();
    let key = PrivateKeyDer::try_from(cert.signing_key.serialize_der()).unwrap();
    let mut roots = RootCertStore::empty();
    roots.add(der.clone()).unwrap();

    let dialer = ClientConfig::builder_with_provider(Arc::new(dialer))
        .with_protocol_versions(&[&rustls::version::TLS13])?
        .with_root_certificates(roots)
        .with_no_client_auth();
    let answerer = ServerConfig::builder_with_provider(Arc::new(answerer))
        .with_protocol_versions(&[&rustls::version::TLS13])?
        .with_no_client_auth()
        .with_single_cert(vec![der], key)?;

    let mut c = ClientConnection::new(Arc::new(dialer), ServerName::try_from("peer.test").unwrap())?;
    let mut s = ServerConnection::new(Arc::new(answerer))?;
    while c.is_handshaking() || s.is_handshaking() {
        let mut wire = Vec::new();
        while c.wants_write() {
            c.write_tls(&mut wire).unwrap();
        }
        let mut read = wire.as_slice();
        while !read.is_empty() {
            s.read_tls(&mut read).unwrap();
            s.process_new_packets()?;
        }
        let mut wire = Vec::new();
        while s.wants_write() {
            s.write_tls(&mut wire).unwrap();
        }
        let mut read = wire.as_slice();
        while !read.is_empty() {
            c.read_tls(&mut read).unwrap();
            c.process_new_packets()?;
        }
    }
    let group = |settled: Option<&'static dyn SupportedKxGroup>| settled.map(|group| group.name());
    Ok([
        group(c.negotiated_key_exchange_group()),
        group(s.negotiated_key_exchange_group()),
    ])
}

const HYBRID: [Option<NamedGroup>; 2] = [Some(NamedGroup::X25519MLKEM768); 2];
const CLASSICAL: [Option<NamedGroup>; 2] = [Some(NamedGroup::X25519); 2];

#[test]
fn the_page_dialing_a_computer_that_takes_only_the_hybrid_settles_on_it() {
    assert_eq!(handshake(svrngs_kx::provider(), aws_lc_only_hybrid()), Ok(HYBRID));
}

/// The other direction, which the page never serves: its half of the
/// exchange as the answerer, so both of the group's halves meet aws-lc's.
#[test]
fn aws_lc_dialing_the_pages_group_alone_settles_on_it() {
    let ours = only(svrngs_kx::X25519MLKEM768, svrngs_kx::provider());
    assert_eq!(handshake(aws_lc_only_hybrid(), ours), Ok(HYBRID));
}

/// A computer not yet upgraded is ring's: the page's X25519 half is taken.
#[test]
fn the_page_dialing_a_ring_computer_falls_back_to_x25519() {
    assert_eq!(
        handshake(svrngs_kx::provider(), ring::default_provider()),
        Ok(CLASSICAL)
    );
}

/// The plant: the handshakes above can fail. A page not yet upgraded is
/// ring's, with no hybrid to offer an end that takes nothing else.
#[test]
fn a_ring_dialer_is_refused_by_an_end_that_takes_only_the_hybrid() {
    let refused = handshake(ring::default_provider(), aws_lc_only_hybrid());
    assert_eq!(
        refused,
        Err(Error::PeerIncompatible(PeerIncompatible::NoKxGroupsInCommon))
    );
}

/// Each refusal the group makes of a peer's share: too short for its ML-KEM
/// half, an encapsulation key FIPS 203 refuses (every coefficient past the
/// modulus), and a short answer to a share it sent.
#[test]
fn a_malformed_share_is_refused() {
    let invalid = Error::PeerMisbehaved(PeerMisbehaved::InvalidKeyShare);
    let group = svrngs_kx::X25519MLKEM768;
    assert_eq!(group.start_and_complete(&[0; 1183]).err(), Some(invalid.clone()));
    assert_eq!(
        group.start_and_complete(&[0xff; 1184 + 32]).err(),
        Some(invalid.clone())
    );
    let short = group.start().unwrap().complete(&[0; 1087]);
    assert_eq!(short.err(), Some(invalid));
}

/// A share of the right ML-KEM half and a wrong X25519 length is ring's to
/// refuse, as the group leaves it.
#[test]
fn a_share_with_a_short_x25519_half_is_refused() {
    let group = svrngs_kx::X25519MLKEM768;
    let sent = group.start().unwrap();
    let whole = sent.pub_key();
    assert!(group.start_and_complete(whole).is_ok());
    assert!(group.start_and_complete(&whole[..whole.len() - 1]).is_err());
}

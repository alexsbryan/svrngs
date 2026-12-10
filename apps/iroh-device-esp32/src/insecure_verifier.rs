// adapted from n0-computer/iroh-esp32-examples server-esp32-s3-psram/src/insecure_verifier.rs@55b1431

//! Relay TLS unverified: the minimal provider can't check RSA chains; iroh authenticates peers by key in QUIC.

use std::sync::Arc;

use rustls::{
    DigitallySignedStruct, SignatureScheme,
    client::danger::{HandshakeSignatureValid, ServerCertVerified, ServerCertVerifier},
    crypto::CryptoProvider,
    pki_types::{CertificateDer, ServerName, UnixTime},
};

/// The callback for [`iroh::tls::CaTlsConfig::custom_server_cert_verifier`] that installs a [`NoCertVerifier`].
pub fn skip_verify() -> iroh_relay::tls::ServerCertVerifierBuilder {
    Arc::new(|crypto_provider| {
        Ok(Arc::new(NoCertVerifier { crypto_provider }) as Arc<dyn ServerCertVerifier>)
    })
}

/// Accepts any server certificate without verification.
#[derive(Debug)]
struct NoCertVerifier {
    crypto_provider: Arc<CryptoProvider>,
}

impl ServerCertVerifier for NoCertVerifier {
    fn verify_server_cert(
        &self,
        _end_entity: &CertificateDer<'_>,
        _intermediates: &[CertificateDer<'_>],
        _server_name: &ServerName<'_>,
        _ocsp_response: &[u8],
        _now: UnixTime,
    ) -> Result<ServerCertVerified, rustls::Error> {
        Ok(ServerCertVerified::assertion())
    }

    fn verify_tls12_signature(
        &self,
        _message: &[u8],
        _cert: &CertificateDer<'_>,
        _dss: &DigitallySignedStruct,
    ) -> Result<HandshakeSignatureValid, rustls::Error> {
        Ok(HandshakeSignatureValid::assertion())
    }

    fn verify_tls13_signature(
        &self,
        _message: &[u8],
        _cert: &CertificateDer<'_>,
        _dss: &DigitallySignedStruct,
    ) -> Result<HandshakeSignatureValid, rustls::Error> {
        Ok(HandshakeSignatureValid::assertion())
    }

    fn supported_verify_schemes(&self) -> Vec<SignatureScheme> {
        self.crypto_provider
            .signature_verification_algorithms
            .supported_schemes()
    }
}

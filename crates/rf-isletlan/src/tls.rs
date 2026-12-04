//! TLS as Islet does it: a self-signed ECDSA P-256 certificate made at start ("CN=Islet LAN"), told in the beacon by its SHA-256; a
//! sender pins that hash (and still checks the handshake's signature), and names the server "islet".

use std::sync::Arc;

use rustls::client::danger::{HandshakeSignatureValid, ServerCertVerified, ServerCertVerifier};
use rustls::crypto::{CryptoProvider, WebPkiSupportedAlgorithms};
use rustls::pki_types::{CertificateDer, PrivateKeyDer, PrivatePkcs8KeyDer, ServerName, UnixTime};
use rustls::{DigitallySignedStruct, SignatureScheme};
use sha2::{Digest, Sha256};

/// The name a sender gives the server (Islet's `TargetHost`).
pub const SERVER_NAME: &str = "islet";

fn provider() -> Arc<CryptoProvider> {
    Arc::new(rustls::crypto::ring::default_provider())
}

/// SHA-256 of a certificate, upper-case hex (what the beacon's `cert` holds).
pub fn cert_hash(cert: &[u8]) -> String {
    crate::proto::hex_upper(&Sha256::digest(cert))
}

pub struct Identity {
    pub cert: CertificateDer<'static>,
    key: Vec<u8>,
    pub hash: String,
}

impl Identity {
    pub fn new() -> anyhow::Result<Identity> {
        let key = rcgen::KeyPair::generate_for(&rcgen::PKCS_ECDSA_P256_SHA256)?;
        let mut params = rcgen::CertificateParams::new(Vec::<String>::new())?;
        let mut dn = rcgen::DistinguishedName::new();
        dn.push(rcgen::DnType::CommonName, "Islet LAN");
        params.distinguished_name = dn;
        let cert = params.self_signed(&key)?;
        let cert = cert.der().clone();
        let hash = cert_hash(cert.as_ref());
        Ok(Identity { cert, key: key.serialize_der(), hash })
    }

    pub fn server_config(&self) -> anyhow::Result<Arc<rustls::ServerConfig>> {
        let key = PrivateKeyDer::Pkcs8(PrivatePkcs8KeyDer::from(self.key.clone()));
        let cfg = rustls::ServerConfig::builder_with_provider(provider())
            .with_safe_default_protocol_versions()?
            .with_no_client_auth()
            .with_single_cert(vec![self.cert.clone()], key)?;
        Ok(Arc::new(cfg))
    }
}

/// Checks a server by the hash its beacon told (any certificate when the beacon told none, as Islet does), and the handshake's
/// signature by that certificate.
#[derive(Debug)]
struct Pinned {
    hash: Option<String>,
    algs: WebPkiSupportedAlgorithms,
}

impl ServerCertVerifier for Pinned {
    fn verify_server_cert(&self, cert: &CertificateDer<'_>, _: &[CertificateDer<'_>], _: &ServerName<'_>, _: &[u8], _: UnixTime) -> Result<ServerCertVerified, rustls::Error> {
        match &self.hash {
            Some(h) if !h.eq_ignore_ascii_case(&cert_hash(cert.as_ref())) => Err(rustls::Error::General("not the certificate the beacon told".into())),
            _ => Ok(ServerCertVerified::assertion()),
        }
    }
    fn verify_tls12_signature(&self, message: &[u8], cert: &CertificateDer<'_>, dss: &DigitallySignedStruct) -> Result<HandshakeSignatureValid, rustls::Error> {
        rustls::crypto::verify_tls12_signature(message, cert, dss, &self.algs)
    }
    fn verify_tls13_signature(&self, message: &[u8], cert: &CertificateDer<'_>, dss: &DigitallySignedStruct) -> Result<HandshakeSignatureValid, rustls::Error> {
        rustls::crypto::verify_tls13_signature(message, cert, dss, &self.algs)
    }
    fn supported_verify_schemes(&self) -> Vec<SignatureScheme> {
        self.algs.supported_schemes()
    }
}

pub fn client_config(pinned_hash: Option<&str>) -> anyhow::Result<Arc<rustls::ClientConfig>> {
    let p = provider();
    let algs = p.signature_verification_algorithms;
    let cfg = rustls::ClientConfig::builder_with_provider(p)
        .with_safe_default_protocol_versions()?
        .dangerous()
        .with_custom_certificate_verifier(Arc::new(Pinned { hash: pinned_hash.map(str::to_string), algs }))
        .with_no_client_auth();
    Ok(Arc::new(cfg))
}

pub fn server_name() -> ServerName<'static> {
    ServerName::try_from(SERVER_NAME).expect("a valid name")
}

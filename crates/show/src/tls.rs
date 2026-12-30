//! The same pages over https, on [`PORT`]: a browser gives WebGPU only to a
//! secure page, and `/webgpu` is the page that needs it. Every connection is
//! unwrapped and passed to the plain server on this phone, so there is one
//! set of routes. The certificate is the phone's own, made once and kept, so
//! a browser that was told to trust it is not asked again; it names no
//! address (the phone's changes with the network), so the browser warns once.

use anyhow::Context;
use rustls::pki_types::{CertificateDer, PrivateKeyDer, PrivatePkcs8KeyDer};
use std::path::Path;
use std::sync::Arc;
use tokio::net::{TcpListener, TcpStream};

pub const PORT: u16 = 8443;

/// The kept certificate and key (DER), made on the first run.
fn identity(dir: &Path) -> anyhow::Result<(Vec<u8>, Vec<u8>)> {
    let (cert, key) = (dir.join("tls-cert.der"), dir.join("tls-key.der"));
    if let (Ok(c), Ok(k)) = (std::fs::read(&cert), std::fs::read(&key)) {
        return Ok((c, k));
    }
    let made = rcgen::generate_simple_self_signed(vec!["v1z".to_owned()])?;
    let (c, k) = (made.cert.der().to_vec(), made.key_pair.serialize_der());
    std::fs::write(&cert, &c)?;
    std::fs::write(&key, &k)?;
    Ok((c, k))
}

/// Serve https on [`PORT`], passing every connection to `to` on this phone.
pub fn spawn(dir: &Path, to: u16) -> anyhow::Result<()> {
    let (cert, key) = identity(dir).context("the https certificate")?;
    let config = rustls::ServerConfig::builder_with_provider(Arc::new(
        rustls::crypto::aws_lc_rs::default_provider(),
    ))
    .with_safe_default_protocol_versions()?
    .with_no_client_auth()
    .with_single_cert(
        vec![CertificateDer::from(cert)],
        PrivateKeyDer::Pkcs8(PrivatePkcs8KeyDer::from(key)),
    )?;
    let acceptor = tokio_rustls::TlsAcceptor::from(Arc::new(config));
    let rt = tokio::runtime::Builder::new_multi_thread()
        .worker_threads(2)
        .enable_all()
        .thread_name("https")
        .build()?;
    let listener = rt.block_on(TcpListener::bind(("0.0.0.0", PORT)))?;
    std::thread::Builder::new()
        .name("https-server".into())
        .spawn(move || {
            rt.block_on(async move {
                loop {
                    let Ok((tcp, _)) = listener.accept().await else {
                        continue;
                    };
                    let acceptor = acceptor.clone();
                    tokio::spawn(async move {
                        // a browser that has not accepted the certificate yet
                        // fails here, and that is all there is to it
                        let Ok(mut secure) = acceptor.accept(tcp).await else {
                            return;
                        };
                        let Ok(mut plain) = TcpStream::connect(("127.0.0.1", to)).await else {
                            return;
                        };
                        let _ = tokio::io::copy_bidirectional(&mut secure, &mut plain).await;
                    });
                }
            })
        })?;
    Ok(())
}

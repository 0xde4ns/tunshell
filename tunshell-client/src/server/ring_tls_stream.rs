use crate::Config;
use anyhow::{Context as AnyhowContext, Result, bail};
use std::{
    convert::TryFrom,
    io,
    iter::FromIterator,
    net::ToSocketAddrs,
    pin::Pin,
    sync::Arc,
    task::{Context, Poll},
    time::Duration,
};
use tokio::{
    io::{AsyncRead, AsyncReadExt, AsyncWrite, AsyncWriteExt},
    net::TcpStream,
};
use tokio_rustls::rustls::{
    self,
    pki_types::{CertificateDer, ServerName},
};
use tokio_rustls::{TlsConnector, client::TlsStream, rustls::ClientConfig};

pub struct TlsServerStream {
    inner: TlsStream<TcpStream>,
}

impl TlsServerStream {
    pub async fn connect(config: &Config, port: u16) -> Result<Self> {
        anyhow::ensure!(
            !config.dangerous_disable_relay_server_verification(),
            "disabling relay certificate verification is no longer supported"
        );
        let mut roots =
            rustls::RootCertStore::from_iter(webpki_roots::TLS_SERVER_ROOTS.iter().cloned());
        if let Some(der) = config.relay_root_certificate_der() {
            roots.add(CertificateDer::from(der))?;
        }
        #[allow(unused_mut)]
        let mut provider = rustls::crypto::ring::default_provider();
        #[cfg(tls_only_aes_gcm)]
        provider.cipher_suites.retain(|suite| {
            matches!(
                suite.suite(),
                rustls::CipherSuite::TLS13_AES_128_GCM_SHA256
                    | rustls::CipherSuite::TLS13_AES_256_GCM_SHA384
                    | rustls::CipherSuite::TLS_ECDHE_ECDSA_WITH_AES_128_GCM_SHA256
                    | rustls::CipherSuite::TLS_ECDHE_ECDSA_WITH_AES_256_GCM_SHA384
                    | rustls::CipherSuite::TLS_ECDHE_RSA_WITH_AES_128_GCM_SHA256
                    | rustls::CipherSuite::TLS_ECDHE_RSA_WITH_AES_256_GCM_SHA384
            )
        });
        let tls_config = ClientConfig::builder_with_provider(Arc::new(provider))
            .with_safe_default_protocol_versions()?
            .with_root_certificates(roots)
            .with_no_client_auth();
        let connector = TlsConnector::from(Arc::new(tls_config));
        let relay_name = ServerName::try_from(config.relay_host().to_owned())?;

        let network_stream = if let Ok(http_proxy) = std::env::var("HTTP_PROXY") {
            log::info!("Connecting to relay server via http proxy {}", http_proxy);

            connect_via_http_proxy(config, port, http_proxy).await?
        } else {
            log::info!("Connecting to relay server over TCP");
            TcpStream::connect((config.relay_host(), port)).await?
        };

        if let Err(err) = socket2::SockRef::from(&network_stream)
            .set_tcp_keepalive(&socket2::TcpKeepalive::new().with_time(Duration::from_secs(30)))
        {
            log::warn!("failed to set tcp keepalive: {}", err);
        }

        let transport_stream = connector.connect(relay_name, network_stream).await?;

        Ok(Self {
            inner: transport_stream,
        })
    }
}

async fn connect_via_http_proxy(
    config: &Config,
    port: u16,
    http_proxy: String,
) -> Result<TcpStream> {
    let proxy_addr = http_proxy.to_socket_addrs()?.next().unwrap();
    let mut proxy_stream = TcpStream::connect(proxy_addr).await?;

    proxy_stream
        .write_all(format!("CONNECT {}:{} HTTP/1.1\n\n", config.relay_host(), port).as_bytes())
        .await?;
    let mut read_buff = [0u8; 1024];

    let read = match proxy_stream.read(&mut read_buff).await? {
        0 => bail!("Failed to read response from http proxy"),
        read @ _ => read,
    };

    let response =
        String::from_utf8(read_buff[..read].to_vec()).context("failed to parse proxy response")?;
    if !response.contains("HTTP/1.1 200") && !response.contains("HTTP/1.0 200") {
        bail!(format!(
            "invalid response returned from http proxy: {}",
            response
        ));
    }

    Ok(proxy_stream)
}

impl AsyncRead for TlsServerStream {
    fn poll_read(
        mut self: Pin<&mut Self>,
        cx: &mut Context<'_>,
        buf: &mut tokio::io::ReadBuf<'_>,
    ) -> Poll<io::Result<()>> {
        Pin::new(&mut self.inner).poll_read(cx, buf)
    }
}

impl AsyncWrite for TlsServerStream {
    fn poll_write(
        mut self: Pin<&mut Self>,
        cx: &mut Context<'_>,
        buf: &[u8],
    ) -> std::task::Poll<Result<usize, io::Error>> {
        Pin::new(&mut self.inner).poll_write(cx, buf)
    }

    fn poll_flush(mut self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<Result<(), io::Error>> {
        Pin::new(&mut self.inner).poll_flush(cx)
    }

    fn poll_shutdown(
        mut self: Pin<&mut Self>,
        cx: &mut Context<'_>,
    ) -> Poll<Result<(), io::Error>> {
        Pin::new(&mut self.inner).poll_shutdown(cx)
    }
}

impl super::AsyncIO for TlsServerStream {}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{ClientMode, network::NetworkPeerConfig};

    #[tokio::test]
    async fn rejects_legacy_insecure_flag_before_connecting() {
        let mut config = Config::new(
            ClientMode::Local,
            "test_session",
            "localhost",
            0,
            0,
            "test_encryption",
            false,
            false,
            NetworkPeerConfig::default(),
        );
        config.set_dangerous_disable_relay_server_verification(true);
        let failure = match TlsServerStream::connect(&config, 0).await {
            Ok(_) => panic!("an insecure relay stream was unexpectedly permitted"),
            Err(error) => error,
        };
        assert_eq!(
            failure.to_string(),
            "disabling relay certificate verification is no longer supported"
        );
    }
}

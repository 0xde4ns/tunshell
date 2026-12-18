use anyhow::{Context, Result};
use rustls::{
    ServerConfig,
    pki_types::{CertificateDer, PrivateKeyDer, pem::PemObject},
};
use std::{
    env,
    net::{IpAddr, Ipv4Addr},
    sync::Arc,
    time::Duration,
};

const DEFAULT_CLIENT_KEY_TIMEOUT_MS: u64 = 3000;
const DEFAULT_CLEAN_EXPIRED_CONNECTION_INTERVAL_MS: u64 = 60_000;
const DEFAULT_WAITING_CONNECTION_EXPIRY_MS: u64 = 3600_000;
const DEFAULT_CONNECTED_CONNECTION_EXPIRY_MS: u64 = 36_000_000;

#[derive(Clone)]
pub struct Config {
    pub bind_ip: IpAddr,
    pub tls_port: u16,
    pub api_port: u16,
    pub tls_config: Arc<ServerConfig>,
    pub tls_key_path: String,
    pub tls_cert_path: String,
    pub client_key_timeout: Duration,
    pub expired_connection_clean_interval: Duration,
    pub waiting_connection_expiry: Duration,
    pub paired_connection_expiry: Duration,
}

impl Config {
    pub fn from_env() -> Result<Config> {
        let tls_port = env::var("TUNSHELL_RELAY_TLS_PORT")?.parse::<u16>()?;
        let api_port = env::var("TUNSHELL_API_PORT")?.parse::<u16>()?;

        Self::from_paths(
            tls_port,
            api_port,
            env::var("TLS_RELAY_CERT")?,
            env::var("TLS_RELAY_PRIVATE_KEY")?,
        )
    }

    pub fn from_paths(
        tls_port: u16,
        api_port: u16,
        tls_cert_path: impl Into<String>,
        tls_key_path: impl Into<String>,
    ) -> Result<Self> {
        let tls_cert_path = tls_cert_path.into();
        let tls_key_path = tls_key_path.into();
        let tls_config =
            ServerConfig::builder_with_provider(Arc::new(rustls::crypto::ring::default_provider()))
                .with_safe_default_protocol_versions()?
                .with_no_client_auth()
                .with_single_cert(
                    Self::parse_tls_cert(tls_cert_path.clone())?,
                    Self::parse_tls_private_key(tls_key_path.clone())?,
                )?;
        let tls_config = Arc::new(tls_config);

        Ok(Config {
            bind_ip: IpAddr::V4(Ipv4Addr::UNSPECIFIED),
            tls_port,
            api_port,
            tls_config,
            tls_cert_path,
            tls_key_path,
            client_key_timeout: Duration::from_millis(DEFAULT_CLIENT_KEY_TIMEOUT_MS),
            expired_connection_clean_interval: Duration::from_millis(
                DEFAULT_CLEAN_EXPIRED_CONNECTION_INTERVAL_MS,
            ),
            waiting_connection_expiry: Duration::from_millis(DEFAULT_WAITING_CONNECTION_EXPIRY_MS),
            paired_connection_expiry: Duration::from_millis(DEFAULT_CONNECTED_CONNECTION_EXPIRY_MS),
        })
    }

    pub(super) fn parse_tls_cert(path: String) -> Result<Vec<CertificateDer<'static>>> {
        let certs: Vec<_> = CertificateDer::pem_file_iter(path)?
            .collect::<Result<_, _>>()
            .context("failed to parse TLS certificate chain")?;
        anyhow::ensure!(!certs.is_empty(), "TLS certificate chain is empty");
        Ok(certs)
    }

    pub(super) fn parse_tls_private_key(path: String) -> Result<PrivateKeyDer<'static>> {
        PrivateKeyDer::from_pem_file(path).context("failed to load TLS private key")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_config_from_paths() {
        let config = Config::from_paths(
            1234,
            1235,
            "certs/development.cert",
            "certs/development.key",
        )
        .unwrap();
        assert_eq!(config.tls_port, 1234);
        assert_eq!(config.api_port, 1235);
        assert!(
            Config::from_paths(1, 2, "certs/development.cert", "certs/development.cert").is_err()
        );
    }
}

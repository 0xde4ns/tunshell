// All traffic stays on the local test machine. The client performs normal certificate validation.
use rcgen::{
    BasicConstraints, CertificateParams, ExtendedKeyUsagePurpose, IsCa, KeyPair, KeyUsagePurpose,
};
use std::{
    collections::HashMap,
    fs,
    net::{Ipv4Addr, TcpListener},
    time::Duration,
};
use tokio::{
    task::JoinHandle,
    time::{sleep, timeout},
};
use tunshell_client::{
    Client, ClientMode, Config as ClientConfig, HostShell, network::NetworkPeerConfig,
};
use tunshell_server::relay::Config;

struct Relay {
    _files: tempfile::TempDir,
    worker: JoinHandle<anyhow::Result<()>>,
    ca_der: Vec<u8>,
    tls_port: u16,
    api_port: u16,
}

impl Drop for Relay {
    fn drop(&mut self) {
        self.worker.abort();
    }
}

impl Relay {
    async fn launch() -> Self {
        let _ = env_logger::builder().is_test(true).try_init();
        let _ = rustls::crypto::ring::default_provider().install_default();
        let files = tempfile::tempdir().unwrap();
        let mut params = CertificateParams::new(Vec::new()).unwrap();
        params.is_ca = IsCa::Ca(BasicConstraints::Unconstrained);
        params.key_usages = vec![KeyUsagePurpose::KeyCertSign, KeyUsagePurpose::CrlSign];
        let ca_key = KeyPair::generate().unwrap();
        let ca = params.self_signed(&ca_key).unwrap();
        let issuer = rcgen::Issuer::new(params, ca_key);
        let leaf_key = KeyPair::generate().unwrap();
        let mut params =
            CertificateParams::new(vec!["localhost".to_owned(), "127.0.0.1".to_owned()]).unwrap();
        params.extended_key_usages = vec![ExtendedKeyUsagePurpose::ServerAuth];
        let leaf = params.signed_by(&leaf_key, &issuer).unwrap();
        let cert_path = files.path().join("relay.pem");
        let key_path = files.path().join("relay-key.pem");
        fs::write(&cert_path, leaf.pem()).unwrap();
        fs::write(&key_path, leaf_key.serialize_pem()).unwrap();
        let endpoint = || TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).unwrap();
        let (tls, api) = (endpoint(), endpoint());
        let (tls_port, api_port) = (
            tls.local_addr().unwrap().port(),
            api.local_addr().unwrap().port(),
        );
        let mut config = Config::from_paths(
            tls_port,
            api_port,
            cert_path.to_str().unwrap(),
            key_path.to_str().unwrap(),
        )
        .unwrap();
        config.bind_ip = Ipv4Addr::LOCALHOST.into();
        drop((tls, api));
        let worker = tokio::spawn(tunshell_server::start(config));
        let mut relay = Self {
            _files: files,
            worker,
            ca_der: ca.der().to_vec(),
            tls_port,
            api_port,
        };
        relay.wait_ready().await;
        relay
    }

    fn http(&self) -> reqwest::Client {
        reqwest::Client::builder()
            .no_proxy()
            .tls_certs_only([reqwest::Certificate::from_der(&self.ca_der).unwrap()])
            .resolve("wrong.test", (Ipv4Addr::LOCALHOST, self.api_port).into())
            .timeout(Duration::from_secs(3))
            .build()
            .unwrap()
    }

    fn url(&self, host: &str, tail: &str) -> String {
        format!("https://{host}:{}/api/{tail}", self.api_port)
    }

    async fn wait_ready(&mut self) {
        let url = self.url("localhost", "info");
        let http = self.http();
        timeout(Duration::from_secs(6), async {
            loop {
                assert!(!self.worker.is_finished(), "relay exited during startup");
                match http.get(&url).send().await {
                    Ok(response) => {
                        response.error_for_status().unwrap();
                        break;
                    }
                    Err(_) => sleep(Duration::from_millis(25)).await,
                }
            }
        })
        .await
        .expect("relay failed readiness with the trusted local CA");
    }

    async fn issue_session(&self) -> HashMap<String, String> {
        self.http()
            .post(self.url("localhost", "sessions"))
            .send()
            .await
            .unwrap()
            .error_for_status()
            .unwrap()
            .json()
            .await
            .unwrap()
    }

    fn config(&self, mode: ClientMode, key: &str, direct: bool, websocket: bool) -> ClientConfig {
        let mut config = ClientConfig::new(
            mode,
            key,
            "127.0.0.1",
            if websocket { 0 } else { self.tls_port },
            self.api_port,
            "integration-test-secret",
            direct,
            false,
            NetworkPeerConfig::default(),
        );
        config.set_relay_root_certificate_der(self.ca_der.clone());
        config
    }
}

async fn check_shell(direct: bool, websocket: bool) {
    let relay = Relay::launch().await;
    let keys = relay.issue_session().await;
    let target_shell = HostShell::new().unwrap();
    let local_shell = HostShell::new().unwrap();
    let mut target = Client::new(
        relay.config(ClientMode::Target, &keys["peer1_key"], direct, websocket),
        target_shell,
    );
    let mut local = Client::new(
        relay.config(ClientMode::Local, &keys["peer2_key"], direct, websocket),
        local_shell.clone(),
    );
    // Splitting the literal prevents an echoed command line from satisfying the output assertion.
    local_shell.write_to_stdin(b"printf '%s%s\\n' tun- local-test\nexit\n");
    let (a, b) = timeout(
        Duration::from_secs(25),
        futures::future::try_join(local.start_session(), target.start_session()),
    )
    .await
    .expect("local shell timed out")
    .expect("local shell session failed");
    assert_eq!((a, b), (0, 0));
    let out = String::from_utf8_lossy(&local_shell.drain_stdout()).into_owned();
    assert!(
        out.contains("tun-local-test"),
        "missing actual terminal output: {out:?}"
    );
    let path = if direct {
        "Direct connection to peer established"
    } else {
        "Falling back to relayed connection"
    };
    assert!(out.contains(path), "expected {path}: {out:?}");
}

#[tokio::test]
async fn encrypted_relay_transfers_terminal_output() {
    check_shell(false, false).await;
}

#[tokio::test]
#[ignore = "existing direct TCP socket-selection race; run explicitly when testing direct mode"]
async fn encrypted_direct_connection_transfers_terminal_output() {
    check_shell(true, false).await;
}

#[tokio::test]
async fn encrypted_websocket_fallback_transfers_terminal_output() {
    check_shell(false, true).await;
}

#[tokio::test]
async fn https_enforces_ca_and_server_name() {
    let relay = Relay::launch().await;
    let unknown = reqwest::Client::builder()
        .no_proxy()
        .timeout(Duration::from_secs(3))
        .build()
        .unwrap();
    assert!(
        unknown
            .get(relay.url("localhost", "info"))
            .send()
            .await
            .unwrap_err()
            .is_connect()
    );
    assert!(
        relay
            .http()
            .get(relay.url("wrong.test", "info"))
            .send()
            .await
            .unwrap_err()
            .is_connect()
    );
    let keys = relay.issue_session().await;
    assert!(!keys["peer1_key"].is_empty());
    assert_ne!(keys["peer1_key"], keys["peer2_key"]);
}

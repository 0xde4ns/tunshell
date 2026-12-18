use crate::TunnelStream;
use crate::p2p::P2PConnection;
use anyhow::Result;
use async_trait::async_trait;
use log::*;
use std::net::{IpAddr, SocketAddr};
use std::pin::Pin;
use std::{
    task::{Context, Poll},
    time::Duration,
};
use tokio::io::{AsyncRead, AsyncWrite};
use tokio::net::{TcpListener, TcpStream};
use tunshell_shared::PeerJoinedPayload;

pub struct TcpConnection {
    peer_info: PeerJoinedPayload,
    listener: Option<TcpListener>,
    socket: Option<TcpStream>,
}

impl AsyncRead for TcpConnection {
    fn poll_read(
        mut self: Pin<&mut Self>,
        cx: &mut Context<'_>,
        buff: &mut tokio::io::ReadBuf<'_>,
    ) -> Poll<std::result::Result<(), std::io::Error>> {
        Pin::new(&mut self.socket.as_mut().unwrap()).poll_read(cx, buff)
    }
}

impl AsyncWrite for TcpConnection {
    fn poll_write(
        mut self: Pin<&mut Self>,
        cx: &mut Context<'_>,
        buff: &[u8],
    ) -> Poll<std::result::Result<usize, std::io::Error>> {
        Pin::new(&mut self.socket.as_mut().unwrap()).poll_write(cx, buff)
    }

    fn poll_flush(
        mut self: Pin<&mut Self>,
        cx: &mut Context<'_>,
    ) -> Poll<std::result::Result<(), std::io::Error>> {
        Pin::new(&mut self.socket.as_mut().unwrap()).poll_flush(cx)
    }

    fn poll_shutdown(
        mut self: Pin<&mut Self>,
        cx: &mut Context<'_>,
    ) -> Poll<std::result::Result<(), std::io::Error>> {
        Pin::new(&mut self.socket.as_mut().unwrap()).poll_shutdown(cx)
    }
}

impl TunnelStream for TcpConnection {}

#[async_trait]
impl P2PConnection for TcpConnection {
    fn new(peer_info: PeerJoinedPayload) -> Self {
        Self {
            peer_info,
            listener: None,
            socket: None,
        }
    }

    async fn bind(&mut self) -> Result<u16> {
        let listener = TcpListener::bind(SocketAddr::from(([0, 0, 0, 0], 0))).await?;
        let port = listener.local_addr()?.port();

        self.listener.replace(listener);

        Ok(port)
    }

    async fn connect(&mut self, peer_port: u16, master_side: bool) -> Result<()> {
        let peer_ip = self.peer_info.peer_ip_address.parse::<IpAddr>()?;
        info!("Attempting direct TCP connection with {peer_ip}");

        // Both peers must select the same socket. Racing dial against accept
        // on both sides can select one end of each of two different sockets.
        let socket = if master_side {
            TcpStream::connect(SocketAddr::new(peer_ip, peer_port)).await?
        } else {
            let listener = self.listener.as_ref().expect("TCP listener must be bound");
            loop {
                // The caller applies the direct connection deadline.
                let (socket, address) = listener.accept().await?;
                if address.ip() == peer_ip {
                    break socket;
                }
                debug!("Ignoring direct TCP connection from unexpected peer {address}");
            }
        };

        socket2::SockRef::from(&socket)
            .set_tcp_keepalive(&socket2::TcpKeepalive::new().with_time(Duration::from_secs(30)))?;
        self.socket.replace(socket);
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use tokio::io::{AsyncReadExt, AsyncWriteExt};
    use tokio::time::timeout;

    #[tokio::test]
    async fn paired_roles_always_select_the_same_socket() {
        for _ in 0..64 {
            let peer = PeerJoinedPayload {
                peer_ip_address: "127.0.0.1".to_owned(),
                peer_key: "test".to_owned(),
                session_nonce: "nonce".to_owned(),
            };
            let mut master = TcpConnection::new(peer.clone());
            let mut follower = TcpConnection::new(peer);
            let master_port = master.bind().await.unwrap();
            let follower_port = follower.bind().await.unwrap();

            timeout(Duration::from_secs(2), async {
                tokio::try_join!(
                    master.connect(follower_port, true),
                    follower.connect(master_port, false),
                )
                .unwrap();
                let master_socket = master.socket.as_ref().unwrap();
                let follower_socket = follower.socket.as_ref().unwrap();
                assert_eq!(
                    master_socket.local_addr().unwrap(),
                    follower_socket.peer_addr().unwrap()
                );
                assert_eq!(
                    follower_socket.local_addr().unwrap(),
                    master_socket.peer_addr().unwrap()
                );
                master.write_all(b"hello").await.unwrap();
                let mut message = [0; 5];
                follower.read_exact(&mut message).await.unwrap();
                assert_eq!(&message, b"hello");
                follower.write_all(b"world").await.unwrap();
                master.read_exact(&mut message).await.unwrap();
                assert_eq!(&message, b"world");
            })
            .await
            .expect("direct TCP pair timed out");
        }
    }
}

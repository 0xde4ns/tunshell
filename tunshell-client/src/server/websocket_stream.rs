use super::tls_stream::TlsServerStream;
use crate::Config;
use anyhow::Result;
use async_tungstenite::{WebSocketStream, client_async, tungstenite::Message};
use futures::{SinkExt, stream::StreamExt};
use log::*;
use std::{
    cmp, io,
    pin::Pin,
    task::{Context, Poll},
};
use tokio::io::{AsyncRead, AsyncWrite};
use tokio_util::compat::*;

pub struct WebsocketServerStream {
    inner: WebSocketStream<Compat<TlsServerStream>>,

    read_buff: Vec<u8>,
}

impl WebsocketServerStream {
    pub async fn connect(config: &Config) -> Result<Self> {
        let tls_stream = TlsServerStream::connect(config, config.relay_ws_port()).await?;

        let url = format!(
            "wss://{}:{}/ws",
            config.relay_host(),
            config.relay_ws_port()
        );
        let (websocket_stream, _) = client_async(url, tls_stream.compat()).await?;

        Ok(Self {
            inner: websocket_stream,
            read_buff: vec![],
        })
    }
}

impl AsyncRead for WebsocketServerStream {
    fn poll_read(
        mut self: Pin<&mut Self>,
        cx: &mut Context<'_>,
        buf: &mut tokio::io::ReadBuf<'_>,
    ) -> Poll<io::Result<()>> {
        if buf.remaining() == 0 {
            return Poll::Ready(Ok(()));
        }
        while self.read_buff.is_empty() {
            let msg = match self.inner.poll_next_unpin(cx) {
                Poll::Ready(Some(Ok(msg))) => msg,
                Poll::Ready(Some(Err(err))) => {
                    error!("error while reading from websocket: {}", err);
                    return Poll::Ready(Err(io::Error::from(io::ErrorKind::BrokenPipe)));
                }
                Poll::Ready(None) => return Poll::Ready(Ok(())),
                Poll::Pending => return Poll::Pending,
            };

            if msg.is_binary() {
                self.read_buff.extend_from_slice(msg.into_data().as_ref());
            }
        }

        let len = cmp::min(buf.remaining(), self.read_buff.len());
        buf.put_slice(&self.read_buff[..len]);
        self.read_buff.drain(..len);

        Poll::Ready(Ok(()))
    }
}

impl AsyncWrite for WebsocketServerStream {
    fn poll_write(
        mut self: Pin<&mut Self>,
        cx: &mut Context<'_>,
        buf: &[u8],
    ) -> std::task::Poll<Result<usize, io::Error>> {
        if buf.is_empty() {
            return Poll::Ready(Ok(0));
        }
        match self.inner.poll_ready_unpin(cx) {
            Poll::Pending => return Poll::Pending,
            Poll::Ready(Err(error)) => return Poll::Ready(Err(io::Error::other(error))),
            Poll::Ready(Ok(())) => {}
        }
        let max_size = self
            .inner
            .get_config()
            .max_frame_size
            .unwrap_or(1024 * 1024);
        let written = cmp::min(max_size, buf.len());
        self.inner
            .start_send_unpin(Message::binary(buf[..written].to_vec()))
            .map_err(io::Error::other)?;
        Poll::Ready(Ok(written))
    }

    fn poll_flush(mut self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<Result<(), io::Error>> {
        // start_send queues a frame; only the underlying sink can confirm it was flushed.
        self.inner.poll_flush_unpin(cx).map_err(io::Error::other)
    }

    fn poll_shutdown(
        mut self: Pin<&mut Self>,
        cx: &mut Context<'_>,
    ) -> Poll<Result<(), io::Error>> {
        self.inner.poll_close_unpin(cx).map_err(|err| {
            error!("error while closing to websocket: {}", err);
            io::Error::from(io::ErrorKind::BrokenPipe)
        })
    }
}

impl super::AsyncIO for WebsocketServerStream {}

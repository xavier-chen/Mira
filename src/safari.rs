// Each camera session owns one ephemeral TLS key and a random URL fragment.
// Only the sender with the fragment can upload frames. No media is persisted.
use crate::Result;
use http_body_util::{BodyExt, Full, Limited};
use hyper::{
    body::{Bytes, Incoming},
    server::conn::http1,
    service::service_fn,
    Request, Response,
};
use hyper_util::rt::{TokioIo, TokioTimer};
use rustls::pki_types::PrivatePkcs8KeyDer;
use std::{convert::Infallible, net::Ipv4Addr, sync::Arc, thread, time::Duration};
use tokio::{
    sync::{oneshot, Semaphore},
    time::timeout,
};
use tokio_rustls::TlsAcceptor;

pub const PORT: u16 = 9711;
const PAGE: &str = include_str!("../ui/safari.html");
pub struct Server {
    stop: Option<oneshot::Sender<()>>,
    worker: Option<thread::JoinHandle<()>>,
}
impl Drop for Server {
    fn drop(&mut self) {
        if let Some(tx) = self.stop.take() {
            let _ = tx.send(());
        }
        if let Some(w) = self.worker.take() {
            let _ = w.join();
        }
    }
}
struct Session {
    host: String,
    token: String,
    sink: gst_app::AppSrc,
}
fn response(status: u16, body: &'static str) -> Response<Full<Bytes>> {
    Response::builder().status(status).header("Content-Type","text/html; charset=utf-8")
        .header("Cache-Control","no-store").header("Referrer-Policy","no-referrer")
        .header("Permissions-Policy","camera=(self), microphone=(), geolocation=()")
        .header("Content-Security-Policy","default-src 'none'; script-src 'unsafe-inline'; style-src 'unsafe-inline'; media-src 'self' blob:; connect-src 'self'; frame-ancestors 'none'; base-uri 'none'")
        .body(Full::new(Bytes::from_static(body.as_bytes()))).unwrap()
}
async fn handle(req: Request<Incoming>, session: &Session) -> Response<Full<Bytes>> {
    let headers = req.headers();
    if headers.get("host").and_then(|h| h.to_str().ok()) != Some(&session.host) {
        return response(403, "");
    }
    if req.method() == "GET" && req.uri().path() == "/" {
        return response(200, PAGE);
    }
    if req.method() != "POST"
        || headers.get("x-camera-key").and_then(|h| h.to_str().ok()) != Some(&session.token)
        || headers
            .get("origin")
            .is_some_and(|origin| origin != format!("https://{}", session.host).as_str())
    {
        return response(403, "");
    }
    if req.uri().path() == "/ready" {
        return response(204, "");
    }
    if req.uri().path() != "/frame"
        || !headers
            .get("content-type")
            .is_some_and(|v| v == "image/jpeg")
    {
        return response(400, "");
    }
    let Ok(Ok(body)) = timeout(
        Duration::from_secs(4),
        Limited::new(req.into_body(), 2 * 1024 * 1024).collect(),
    )
    .await
    else {
        return response(413, "");
    };
    let bytes = body.to_bytes();
    if !bytes.starts_with(&[0xff, 0xd8]) || !bytes.ends_with(&[0xff, 0xd9]) {
        return response(400, "");
    }
    if session
        .sink
        .push_buffer(gst::Buffer::from_slice(bytes))
        .is_err()
    {
        return response(503, "");
    }
    response(204, "")
}
impl Server {
    pub fn start(addr: Ipv4Addr, key: &str, sink: gst_app::AppSrc) -> Result<Self> {
        let listener = std::net::TcpListener::bind((addr, PORT))?;
        listener.set_nonblocking(true)?;
        let cert = rcgen::generate_simple_self_signed(vec![addr.to_string()])?;
        let privkey = PrivatePkcs8KeyDer::from(cert.signing_key.serialize_der());
        #[allow(deprecated)] // ring is the selected Rustls provider for this build.
        let tls = rustls::ServerConfig::builder_with_provider(Arc::new(
            rustls::crypto::ring::default_provider(),
        ))
        .with_safe_default_protocol_versions()?
        .with_no_client_auth()
        .with_single_cert(vec![cert.cert.der().clone()], privkey.into())?;
        let tls = TlsAcceptor::from(Arc::new(tls));
        let session = Arc::new(Session {
            host: format!("{addr}:{PORT}"),
            token: key.into(),
            sink,
        });
        let (tx, mut rx) = oneshot::channel();
        let rt = tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()?;
        let listener = {
            let _guard = rt.enter();
            tokio::net::TcpListener::from_std(listener)?
        };
        let worker = thread::spawn(move || {
            rt.block_on(async move {
                let permits = Arc::new(Semaphore::new(12));
                loop {
                    let accepted =
                        tokio::select! { _ = &mut rx => break, stream = listener.accept() => stream };
                    let Ok((tcp, _)) = accepted else { break };
                    let Ok(permit) = permits.clone().try_acquire_owned() else {
                        continue;
                    };
                    let tls = tls.clone();
                    let s = session.clone();
                    tokio::spawn(async move {
                        let _permit = permit;
                        let _ = tcp.set_nodelay(true);
                        let Ok(Ok(stream)) = timeout(Duration::from_secs(6), tls.accept(tcp)).await
                        else {
                            return;
                        };
                        let handler = service_fn(move |request| {
                            let s = s.clone();
                            async move { Ok::<_, Infallible>(handle(request, &s).await) }
                        });
                        let _ = http1::Builder::new()
                            .timer(TokioTimer::new())
                            .header_read_timeout(Duration::from_secs(15))
                            .max_buf_size(32768)
                            .serve_connection(TokioIo::new(stream), handler)
                            .await;
                    });
                }
            })
        });
        Ok(Self {
            stop: Some(tx),
            worker: Some(worker),
        })
    }
}

//! Desktop networking services (HTTP/1.1, SSE streaming, WebSocket, URL parser, libsoup FFI).

pub mod http_codec;
pub mod http_native;
pub mod http_stream;
pub(crate) mod libsoup_sys;
pub mod url;
pub mod websocket;

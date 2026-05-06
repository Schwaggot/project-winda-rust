use std::io::{self, BufRead, BufReader, Write};
use std::sync::mpsc::{self, Receiver, Sender, SyncSender};
use std::thread;

use interprocess::local_socket::{
    prelude::*, GenericFilePath, GenericNamespaced, ListenerOptions, Name, Stream,
};

use crate::screenshot;

const SOCKET_NAME: &str = "project-winda.sock";
const FS_FALLBACK: &str = "/tmp/project-winda.sock";

/// A request from the IPC thread to the main thread asking for a screenshot.
/// `response` is a oneshot used to deliver the saved path or an error back to the
/// connected client.
pub struct ScreenshotRequest {
    pub path: String,
    pub response: SyncSender<Result<String, String>>,
}

fn make_name() -> io::Result<Name<'static>> {
    if GenericNamespaced::is_supported() {
        SOCKET_NAME.to_ns_name::<GenericNamespaced>()
    } else {
        FS_FALLBACK.to_fs_name::<GenericFilePath>()
    }
}

/// Spawns a background thread that listens on a local socket and forwards
/// `snap` requests to the main thread via the returned channel.
///
/// Wire protocol (newline-terminated):
///   request  : `snap [path]\n`   (path optional; defaults to `screenshot.png`)
///   response : `ok <path>\n`  or  `err <message>\n`
pub fn start_listener() -> io::Result<Receiver<ScreenshotRequest>> {
    let (tx, rx) = mpsc::channel::<ScreenshotRequest>();
    let name = make_name()?;
    let listener = ListenerOptions::new()
        .name(name)
        .try_overwrite(true)
        .reclaim_name(true)
        .create_sync()?;

    eprintln!("[ipc] listening on {}", SOCKET_NAME);

    thread::spawn(move || {
        for conn in listener.incoming() {
            match conn {
                Ok(stream) => handle_connection(stream, &tx),
                Err(e) => eprintln!("[ipc] accept error: {}", e),
            }
        }
    });

    Ok(rx)
}

fn handle_connection(stream: Stream, tx: &Sender<ScreenshotRequest>) {
    let mut reader = BufReader::new(stream);
    let mut line = String::new();
    if let Err(e) = reader.read_line(&mut line) {
        eprintln!("[ipc] read error: {}", e);
        return;
    }
    let cmd = line.trim();

    let response = if let Some(rest) = cmd.strip_prefix("snap") {
        let path = rest.trim();
        let path = if path.is_empty() {
            screenshot::default_filename()
        } else {
            path.to_string()
        };
        let (resp_tx, resp_rx) = mpsc::sync_channel::<Result<String, String>>(1);
        if tx
            .send(ScreenshotRequest {
                path,
                response: resp_tx,
            })
            .is_err()
        {
            "err main thread gone".to_string()
        } else {
            match resp_rx.recv() {
                Ok(Ok(p)) => format!("ok {}", p),
                Ok(Err(e)) => format!("err {}", e),
                Err(_) => "err no response".to_string(),
            }
        }
    } else {
        format!("err unknown command: {:?}", cmd)
    };

    let mut stream = reader.into_inner();
    let _ = writeln!(stream, "{}", response);
}

/// Connect to a running instance and send a `snap` request. Prints the
/// server's response line to stdout. Returns the response so callers can
/// react to the outcome.
pub fn snap_subcommand(path: Option<&str>) -> io::Result<String> {
    let name = make_name()?;
    let mut conn = BufReader::new(Stream::connect(name)?);
    let cmd = match path {
        Some(p) => format!("snap {}\n", p),
        None => "snap\n".to_string(),
    };
    conn.get_mut().write_all(cmd.as_bytes())?;
    let mut response = String::new();
    conn.read_line(&mut response)?;
    print!("{}", response);
    Ok(response)
}

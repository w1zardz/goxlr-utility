use actix_cors::Cors;
use actix_multipart::Multipart;
use actix_web::dev::ServerHandle;
use actix_web::http::header::ContentType;
use actix_web::middleware::Condition;
use actix_web::web::Data;
use actix_web::{App, HttpRequest, HttpResponse, HttpServer, get, post, web};
use actix_ws::{AggregatedMessage, CloseCode, CloseReason, Session};
use anyhow::{Result, anyhow};
use futures_util::StreamExt;
use include_dir::{Dir, include_dir};
use jsonpath_rust::JsonPath;
use log::{debug, error, info, warn};
use mime_guess::MimeGuess;
use mime_guess::mime::IMAGE_PNG;
use serde::Serialize;
use serde_json::Value;
use std::collections::HashMap;
use std::fs::OpenOptions;
use std::io::Write;
use std::path::{Component, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{Duration, Instant};
use std::{env, fs};
use tokio::sync::broadcast::Sender as BroadcastSender;
use tokio::sync::broadcast::error::RecvError;
use tokio::sync::oneshot::Sender;
use tokio::sync::{RwLock, oneshot};

use crate::PatchEvent;
use crate::files::{FilePaths, find_file_in_path};
use goxlr_ipc::{
    DaemonRequest, DaemonResponse, DaemonStatus, HttpSettings, Scribble, WebsocketRequest,
    WebsocketResponse,
};
use goxlr_scribbles::get_scribble_png;
use goxlr_types::FaderName;

use crate::primary_worker::{DeviceCommand, DeviceSender};
use crate::servers::server_packet::handle_packet;

const WEB_CONTENT: Dir = include_dir!("./daemon/web-content/");
const MAX_FIRMWARE_SIZE: usize = 64 * 1024 * 1024;
const WS_PING_INTERVAL: Duration = Duration::from_secs(30);
const WS_PONG_TIMEOUT: Duration = Duration::from_secs(70);
const WS_SEND_TIMEOUT: Duration = Duration::from_secs(5);
static FIRMWARE_UPLOAD_SEQ: AtomicU64 = AtomicU64::new(0);

struct AppData {
    usb_tx: DeviceSender,
    broadcast_tx: BroadcastSender<PatchEvent>,
    file_paths: FilePaths,
    bind_address: String,

    scribble_state: RwLock<HashMap<(String, FaderName), ScribbleState>>,
}

#[derive(Debug, Default)]
struct ScribbleState {
    scribble_config: Option<Scribble>,
    png_data: Option<Vec<u8>>,
}

pub async fn spawn_http_server(
    usb_tx: DeviceSender,
    handle_tx: Sender<Result<Option<ServerHandle>>>,
    broadcast_tx: tokio::sync::broadcast::Sender<PatchEvent>,
    settings: HttpSettings,
    file_paths: FilePaths,
) {
    // Create immutable AppData ONCE with fine-grained RwLock only around the scribble PNG cache.
    let app_data = Data::new(AppData {
        broadcast_tx: broadcast_tx.clone(),
        usb_tx: usb_tx.clone(),
        file_paths: file_paths.clone(),
        bind_address: settings.bind_address.clone(),
        scribble_state: RwLock::new(HashMap::new()),
    });

    let server = HttpServer::new(move || {
        let cors = Cors::default()
            .allowed_origin_fn(|origin, _req_head| {
                origin
                    .to_str()
                    .ok()
                    .and_then(origin_host)
                    .is_some_and(is_loopback_host)
            })
            .allow_any_method()
            .allow_any_header()
            .max_age(300);
        App::new()
            .wrap(Condition::new(settings.cors_enabled, cors))
            .app_data(app_data.clone())
            .service(websocket)
            .service(execute_command)
            .service(get_devices)
            .service(get_sample)
            .service(get_scribble)
            .service(get_path)
            .service(upload_firmware)
            .default_service(web::to(default))
    })
    .workers(2)
    .shutdown_timeout(2)
    .bind((settings.bind_address.clone(), settings.port));

    if let Err(e) = server {
        // Log the Error Message..
        warn!("Unable to Start HTTP Server: {}", e);

        // Let 'Upstream' know an error has occurred
        let _ = handle_tx.send(Err(anyhow!(e)));

        // Give up :D
        return;
    }

    // Run the server..
    let server = server.unwrap().run();
    info!(
        "Started GoXLR configuration interface at http://{}:{}/",
        settings.bind_address.as_str(),
        settings.port,
    );

    // Let upstream know we're running...
    let _ = handle_tx.send(Ok(Some(server.handle())));

    // Wait for the server to exit with its reason
    let result = server.await;
    if result.is_err() {
        error!("HTTP Server Stopped with Error: {}", result.err().unwrap());
        return;
    }

    info!("HTTP Server Stopped.");
}

#[derive(Serialize)]
struct WsResponse(WebsocketResponse);

#[get("/api/websocket")]
async fn websocket(
    app_data: Data<AppData>,
    req: HttpRequest,
    body: web::Payload,
) -> Result<HttpResponse, actix_web::Error> {
    if !request_origin_allowed(&req, &app_data.bind_address) {
        warn!("Rejected WebSocket request from disallowed Origin");
        return Ok(HttpResponse::Forbidden().finish());
    }
    let mut usb_tx = app_data.usb_tx.clone();
    let mut broadcast_rx = app_data.broadcast_tx.subscribe();

    let (response, mut session, msg_stream) = actix_ws::handle(&req, body)?;

    // Spawn the handler (this is now where we do stuff)
    actix_web::rt::spawn(async move {
        let mut msg_stream = msg_stream.aggregate_continuations();
        let mut ping_interval = tokio::time::interval(WS_PING_INTERVAL);
        ping_interval.tick().await;
        let mut last_seen = Instant::now();

        let close_reason = loop {
            tokio::select! {
                _ = ping_interval.tick() => {
                    if last_seen.elapsed() > WS_PONG_TIMEOUT {
                        warn!("WebSocket client timed out, closing dead session");
                        break Some(CloseReason {
                            code: CloseCode::Away,
                            description: Some("Client ping timeout".to_string()),
                        });
                    }
                    if tokio::time::timeout(WS_SEND_TIMEOUT, session.ping(b"")).await.map_or(true, |r| r.is_err()) {
                        break Some(CloseReason {
                            code: CloseCode::Away,
                            description: Some("Ping failed".to_string()),
                        });
                    }
                }
                patch_result = broadcast_rx.recv() => {
                    match patch_result {
                        Ok(patch) => {
                            let message = WsResponse(WebsocketResponse {
                                id: u64::MAX,
                                data: DaemonResponse::Patch(patch.data),
                            });
                            if let Err(e) = send_response(message, &mut session).await {
                                break e;
                            }
                        }
                        Err(RecvError::Lagged(skipped)) => {
                            warn!("WebSocket client lagged by {skipped} patches; closing to force clean resync");
                            break Some(CloseReason {
                                code: CloseCode::Again,
                                description: Some("Broadcast lagged, reconnect to resync".to_string()),
                            });
                        }
                        Err(RecvError::Closed) => {
                            break None;
                        }
                    }
                }
                msg = msg_stream.next() => {
                    let Some(Ok(msg)) = msg else {
                        break None;
                    };
                    last_seen = Instant::now();
                    match msg {
                        AggregatedMessage::Ping(msg) => {
                            match tokio::time::timeout(WS_SEND_TIMEOUT, session.pong(&msg)).await {
                                Ok(Ok(())) => {}
                                Ok(Err(e)) => {
                                    error!("Failed to send Pong: {}", e);
                                    break Some(CloseReason {
                                        code: CloseCode::Error,
                                        description: Some(format!("Failed to Send Pong: {}", e)),
                                    });
                                }
                                Err(_) => {
                                    warn!("Timed out sending Pong to slow/dead WebSocket peer");
                                    break Some(CloseReason {
                                        code: CloseCode::Away,
                                        description: Some("Pong send timeout".to_string()),
                                    });
                                }
                            }
                        }
                        AggregatedMessage::Text(msg) => {
                            match serde_json::from_slice::<WebsocketRequest>(msg.as_ref()) {
                                Ok(request) => {
                                    let request_id = request.id;
                                    let result = handle_packet(request.data, &mut usb_tx).await;
                                    let response = match result {
                                        Ok(resp) => {
                                            match resp {
                                                DaemonResponse::Ok => {
                                                    WsResponse(WebsocketResponse {
                                                        id: request_id,
                                                        data: DaemonResponse::Ok,
                                                    })
                                                }
                                                DaemonResponse::Error(error) => {
                                                    WsResponse(WebsocketResponse {
                                                        id: request_id,
                                                        data: DaemonResponse::Error(error),
                                                    })
                                                }
                                                DaemonResponse::Status(status) => {
                                                    WsResponse(WebsocketResponse {
                                                        id: request_id,
                                                        data: DaemonResponse::Status(status),
                                                    })
                                                }
                                                DaemonResponse::MicLevel(level) => {
                                                    WsResponse(WebsocketResponse {
                                                        id: request_id,
                                                        data: DaemonResponse::MicLevel(level),
                                                    })
                                                }
                                                _ => {
                                                    // This should never fucking happen
                                                    break Some(CloseReason {
                                                        code: CloseCode::Abnormal,
                                                        description: Some("Unexpected Message Type".to_string()),
                                                    });
                                                }
                                            }
                                        },
                                        Err(error) => {
                                            WsResponse(WebsocketResponse {
                                                id: request_id,
                                                data: DaemonResponse::Error(error.to_string()),
                                            })
                                        }
                                    };
                                    if let Err(e) = send_response(response, &mut session).await {
                                        break e;
                                    }
                                }
                                Err(error) => {
                                    // Ok, we weren't able to deserialise the request into a proper object, we
                                    // now need to confirm whether it was at least valid JSON with a request id
                                    warn!("Error Deserialising Request to Object: {}", error);
                                    warn!("Original Request: {}", msg);

                                    debug!("Attempting Low Level request Id Extraction..");
                                    let request: serde_json::Result<Value> = serde_json::from_str(msg.as_ref());
                                    match request {
                                        Ok(value) => {
                                            if let Some(request_id) = value["id"].as_u64() {
                                                let response = WsResponse(WebsocketResponse {
                                                    id: request_id,
                                                    data: DaemonResponse::Error(error.to_string()),
                                                });
                                                if let Err(e) = send_response(response, &mut session).await {
                                                    break e;
                                                }
                                            } else {
                                                warn!("id missing, Cannot continue. Closing connection");
                                                let error = CloseReason {
                                                    code: CloseCode::Invalid,
                                                    description: Some(String::from(
                                                        "Missing or invalid Request ID",
                                                    )),
                                                };
                                                break Some(error);
                                            }
                                        }
                                        Err(error) => {
                                            warn!("JSON structure is invalid, closing connection.");
                                            let error = CloseReason {
                                                code: CloseCode::Invalid,
                                                description: Some(error.to_string()),
                                            };
                                            break Some(error);
                                        }
                                    }
                                }
                            }
                        }
                        AggregatedMessage::Binary(_) => {
                            error!("Received Binary Message, aborting!");
                            break Some(CloseReason {
                                code: CloseCode::Unsupported,
                                description: Some("Binary is not Supported".to_string()),
                            });
                        }
                        AggregatedMessage::Pong(_) => {}
                        AggregatedMessage::Close(reason) => {
                            break reason;
                        }
                    }
                }
                else => {
                    break None;
                }
            }
        };

        let _ = tokio::time::timeout(WS_SEND_TIMEOUT, session.close(close_reason)).await;
    });

    Ok(response)
}

/// Serialises and sends a WsResponse to a Session
async fn send_response(res: WsResponse, session: &mut Session) -> Result<(), Option<CloseReason>> {
    match serde_json::to_string(&res) {
        Ok(text) => match tokio::time::timeout(WS_SEND_TIMEOUT, session.text(text)).await {
            Ok(Ok(())) => {}
            Ok(Err(e)) => {
                error!("Failed to send response: {}", e);
                return Err(Some(CloseReason {
                    code: CloseCode::Error,
                    description: Some(e.to_string()),
                }));
            }
            Err(_) => {
                warn!("Timed out sending WebSocket frame to slow/dead peer");
                return Err(Some(CloseReason {
                    code: CloseCode::Away,
                    description: Some("WebSocket send timeout".to_string()),
                }));
            }
        },
        Err(e) => {
            error!("Failed to serialize response: {}", e);
            return Err(Some(CloseReason {
                code: CloseCode::Error,
                description: Some(format!("Serialization Error: {}", e)),
            }));
        }
    }
    Ok(())
}

// So, fun note, according to the actix manual, web::Json uses serde_json to deserialise, good
// news everybody! So do we.. :)
#[post("/api/command")]
async fn execute_command(
    req: HttpRequest,
    request: web::Json<DaemonRequest>,
    app_data: Data<AppData>,
) -> HttpResponse {
    if !request_origin_allowed(&req, &app_data.bind_address) {
        warn!("Rejected /api/command from disallowed Origin");
        return HttpResponse::Forbidden().finish();
    }
    let mut usb_tx = app_data.usb_tx.clone();

    // Errors propagate weirdly in the javascript world, so send all as OK, and handle there.
    match handle_packet(request.0, &mut usb_tx).await {
        Ok(result) => HttpResponse::Ok().json(result),
        Err(error) => HttpResponse::Ok().json(DaemonResponse::Error(error.to_string())),
    }
}

#[get("/api/get-devices")]
async fn get_devices(app_data: Data<AppData>) -> HttpResponse {
    if let Ok(response) = get_status(app_data).await {
        return HttpResponse::Ok().json(&response);
    }
    HttpResponse::InternalServerError().finish()
}

#[get("/api/path")]
async fn get_path(app_data: Data<AppData>, req: HttpRequest) -> HttpResponse {
    let params = web::Query::<HashMap<String, String>>::from_query(req.query_string());
    if let Ok(params) = params {
        if let Some(path) = params.get("path") {
            if let Ok(status) = get_status(app_data).await {
                if let Ok(value) = serde_json::to_value(status) {
                    if let Ok(result) = value.query(path) {
                        return HttpResponse::Ok().json(result);
                    } else {
                        warn!("Invalid Path Provided..");
                    }
                } else {
                    warn!("Unable to Parse DaemonStatus..");
                }
            } else {
                warn!("Unable to Fetch Daemon Status..");
            }
        } else {
            warn!("Path Parameter Not Found..");
        }
    } else {
        warn!("Unable to Parse Parameters..");
    }

    HttpResponse::InternalServerError().finish()
}

#[get("/files/scribble/{serial}/{fader}.png")]
async fn get_scribble(
    path: web::Path<(String, FaderName)>,
    app_data: Data<AppData>,
) -> HttpResponse {
    let (serial, fader) = path.into_inner();
    let final_width = 128;
    let final_height = 64;

    // Fetch status without holding any lock so concurrent HTTP/WS requests never stall.
    let mut usb_tx = app_data.usb_tx.clone();
    let scribble = handle_packet(DaemonRequest::GetStatus, &mut usb_tx)
        .await
        .ok()
        .and_then(|response| match response {
            DaemonResponse::Status(status) => status
                .mixers
                .get(&serial)
                .and_then(|mixer| mixer.fader_status[fader].scribble.clone()),
            _ => None,
        });

    let Some(scribble) = scribble else {
        return HttpResponse::NotFound().finish();
    };

    let cache_key = (serial.clone(), fader);
    {
        let cache = app_data.scribble_state.read().await;
        if let Some(state) = cache.get(&cache_key)
            && state.scribble_config.as_ref() == Some(&scribble)
            && let Some(png_data) = &state.png_data
        {
            debug!("Returning Cached Scribble Image for {} - {}", serial, fader);
            let mut builder = HttpResponse::Ok();
            builder.insert_header(ContentType(IMAGE_PNG));
            return builder.body(png_data.clone());
        }
    }

    debug!("Building Scribble Image for {} - {}", serial, fader);
    let mut icon_path = None;
    if let Some(file) = &scribble.file_name {
        let candidate = PathBuf::from(file);
        if candidate.is_absolute()
            || candidate.components().any(|c| {
                matches!(
                    c,
                    Component::ParentDir | Component::RootDir | Component::Prefix(_)
                )
            })
        {
            warn!("Blocked unsafe scribble icon path: {}", file);
            return HttpResponse::Forbidden().finish();
        }
        icon_path = Some(app_data.file_paths.icons.join(candidate));
    }

    let bottom_text = scribble.bottom_text.clone();
    let left_text = scribble.left_text.clone();
    let inverted = scribble.inverted;
    let rendered = tokio::task::spawn_blocking(move || {
        get_scribble_png(
            icon_path,
            bottom_text,
            left_text,
            inverted,
            final_width,
            final_height,
        )
    })
    .await;

    if let Ok(Ok(png)) = rendered {
        let mut cache = app_data.scribble_state.write().await;
        cache.insert(
            cache_key,
            ScribbleState {
                scribble_config: Some(scribble),
                png_data: Some(png.clone()),
            },
        );

        debug!("Creating Image {}x{}", final_width, final_height);

        let mut builder = HttpResponse::Ok();
        builder.insert_header(ContentType(IMAGE_PNG));
        return builder.body(png);
    }

    debug!("Unable to Build Image: {} - {}", serial, fader);
    HttpResponse::NotFound().finish()
}

#[get("/files/samples/{sample}")]
async fn get_sample(sample: web::Path<String>, app_data: Data<AppData>) -> HttpResponse {
    let sample_path = app_data.file_paths.samples.clone();

    let sample = sample.into_inner();
    let path = PathBuf::from(sample);

    if path.components().any(|part| part == Component::ParentDir) {
        // The path provided attempts to leave the samples dir, reject it.
        return HttpResponse::Forbidden().finish();
    }

    debug!("Attempting to Find {:?} in {:?}", path, sample_path);
    let file = find_file_in_path(sample_path, path);
    if let Some(path) = file {
        debug!("Found at {:?}", path);
        match fs::read(&path) {
            Ok(bytes) => {
                let mime_type = MimeGuess::from_path(&path).first_or_octet_stream();
                let mut builder = HttpResponse::Ok();
                builder.insert_header(ContentType(mime_type));
                return builder.body(bytes);
            }
            Err(err) => {
                warn!("Unable to read sample {:?}: {}", path, err);
                return HttpResponse::NotFound().finish();
            }
        }
    }

    HttpResponse::NotFound().finish()
}

#[post("/firmware-upload/{serial}")]
async fn upload_firmware(
    req: HttpRequest,
    path: web::Path<String>,
    mut payload: Multipart,
    app_data: Data<AppData>,
) -> HttpResponse {
    let serial = path.into_inner();
    if !is_valid_serial_param(&serial) {
        return HttpResponse::BadRequest().body("Invalid device serial");
    }
    if !request_origin_allowed(&req, &app_data.bind_address) {
        warn!("Rejected /firmware-upload from disallowed Origin");
        return HttpResponse::Forbidden().finish();
    }

    let upload_id = FIRMWARE_UPLOAD_SEQ.fetch_add(1, Ordering::Relaxed);
    let file_path = env::temp_dir().join(format!(
        "goxlr-fw-{serial}-{}-{upload_id}.bin",
        std::process::id()
    ));

    let mut field = match payload.next().await {
        Some(Ok(field)) => field,
        Some(Err(e)) => {
            return HttpResponse::InternalServerError()
                .body(format!("Error processing multipart: {e}"));
        }
        None => return HttpResponse::BadRequest().body("No file found in request"),
    };

    let mut file = match OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(&file_path)
    {
        Ok(f) => f,
        Err(e) => {
            return HttpResponse::InternalServerError().body(format!("Failed to create file: {e}"));
        }
    };

    let mut total_bytes: usize = 0;
    while let Some(chunk) = field.next().await {
        match chunk {
            Ok(data) => {
                total_bytes = total_bytes.saturating_add(data.len());
                if total_bytes > MAX_FIRMWARE_SIZE {
                    drop(file);
                    let _ = fs::remove_file(&file_path);
                    return HttpResponse::PayloadTooLarge()
                        .body("Firmware file exceeds maximum allowed size");
                }
                if let Err(e) = file.write_all(&data) {
                    drop(file);
                    let _ = fs::remove_file(&file_path);
                    return HttpResponse::InternalServerError()
                        .body(format!("Failed to write file: {e}"));
                }
            }
            Err(e) => {
                drop(file);
                let _ = fs::remove_file(&file_path);
                return HttpResponse::InternalServerError()
                    .body(format!("Error reading file chunk: {e}"));
            }
        }
    }
    drop(file);

    // When we get here, the file has been uploaded successfully...
    let (tx, rx) = oneshot::channel();
    if let Err(e) = app_data
        .usb_tx
        .send(DeviceCommand::RunFirmwareUpdate(
            serial,
            Some(file_path.clone()),
            false,
            tx,
        ))
        .await
    {
        let _ = fs::remove_file(&file_path);
        return HttpResponse::InternalServerError().body(format!("Error Occurred: {e}"));
    }

    match rx.await {
        Ok(Ok(())) => HttpResponse::Ok().json(DaemonResponse::Ok),
        Ok(Err(e)) => {
            let _ = fs::remove_file(&file_path);
            HttpResponse::Conflict().json(DaemonResponse::Error(e.to_string()))
        }
        Err(e) => {
            let _ = fs::remove_file(&file_path);
            HttpResponse::InternalServerError().body(format!("Error Occurred: {e}"))
        }
    }
}

async fn default(req: HttpRequest) -> HttpResponse {
    let path = if req.path() == "/" || req.path() == "" {
        "/index.html"
    } else {
        req.path()
    };
    let path_part = &path[1..path.len()];
    let file = WEB_CONTENT.get_file(path_part);
    if let Some(file) = file {
        let mime_type = MimeGuess::from_path(path).first_or_octet_stream();
        let mut builder = HttpResponse::Ok();
        builder.insert_header(ContentType(mime_type));
        builder.body(file.contents())
    } else {
        HttpResponse::NotFound().finish()
    }
}

async fn get_status(app_data: Data<AppData>) -> Result<DaemonStatus> {
    let mut usb_tx = app_data.usb_tx.clone();
    let request = DaemonRequest::GetStatus;

    let result = handle_packet(request, &mut usb_tx).await?;
    match result {
        DaemonResponse::Status(status) => Ok(status),
        _ => Err(anyhow!("Unexpected Daemon Status Result: {:?}", result)),
    }
}

fn is_valid_serial_param(serial: &str) -> bool {
    !serial.is_empty()
        && serial.len() <= 64
        && serial
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_')
}

fn origin_host(origin: &str) -> Option<&str> {
    let rest = origin
        .strip_prefix("http://")
        .or_else(|| origin.strip_prefix("https://"))
        .or_else(|| origin.strip_prefix("tauri://"))?;
    let authority = rest.split('/').next()?;
    if authority.starts_with('[') {
        let end = authority.find(']')?;
        Some(&authority[..=end])
    } else {
        Some(authority.split(':').next()?)
    }
}

fn is_loopback_host(host: &str) -> bool {
    host.eq_ignore_ascii_case("localhost")
        || host == "127.0.0.1"
        || host == "[::1]"
        || host.eq_ignore_ascii_case("tauri.localhost")
}

fn is_allowed_origin(origin: &str, bind_address: &str, request_host: Option<&str>) -> bool {
    // Local HTML apps such as Stream Deck plugins send "file://"; web pages cannot forge this.
    if origin.eq_ignore_ascii_case("file://") {
        return true;
    }
    let Some(host) = origin_host(origin) else {
        return false;
    };
    if is_loopback_host(host) {
        return true;
    }
    if bind_address == "0.0.0.0" {
        if let Some(req_host) = request_host {
            let req_hostname = if req_host.starts_with('[') {
                req_host
                    .find(']')
                    .map(|end| &req_host[..=end])
                    .unwrap_or(req_host)
            } else {
                req_host.split(':').next().unwrap_or(req_host)
            };
            return host.eq_ignore_ascii_case(req_hostname);
        }
        return false;
    }
    host.eq_ignore_ascii_case(bind_address)
}

fn request_origin_allowed(req: &HttpRequest, bind_address: &str) -> bool {
    let Some(raw) = req.headers().get(actix_web::http::header::ORIGIN) else {
        // Non-browser native clients (DeskSwitch, goxlr-client, curl) do not send Origin.
        return true;
    };
    let Ok(origin) = raw.to_str() else {
        return false;
    };
    let host_header = req
        .headers()
        .get(actix_web::http::header::HOST)
        .and_then(|h| h.to_str().ok());
    is_allowed_origin(origin, bind_address, host_header)
}

#[cfg(test)]
mod tests {
    use super::{is_allowed_origin, is_valid_serial_param};

    #[test]
    fn validates_firmware_upload_serial_against_traversal() {
        assert!(is_valid_serial_param("S190900000ABC"));
        assert!(is_valid_serial_param("UNKNOWN-SN-0"));
        assert!(!is_valid_serial_param(""));
        assert!(!is_valid_serial_param("../evil"));
        assert!(!is_valid_serial_param("a/b"));
        assert!(!is_valid_serial_param("a\\b"));
    }

    #[test]
    fn enforces_loopback_and_same_host_origin_policy() {
        assert!(is_allowed_origin(
            "http://localhost:14564",
            "localhost",
            None
        ));
        assert!(is_allowed_origin(
            "http://127.0.0.1:14564",
            "localhost",
            None
        ));
        assert!(is_allowed_origin(
            "http://tauri.localhost",
            "localhost",
            None
        ));
        assert!(is_allowed_origin("file://", "localhost", None));
        assert!(!is_allowed_origin("null", "localhost", None));
        assert!(!is_allowed_origin(
            "https://evil.example",
            "localhost",
            None
        ));
        assert!(!is_allowed_origin(
            "http://localhost.evil.example",
            "localhost",
            None
        ));
        assert!(is_allowed_origin(
            "http://192.168.1.10:14564",
            "0.0.0.0",
            Some("192.168.1.10:14564")
        ));
        assert!(!is_allowed_origin(
            "https://evil.example",
            "0.0.0.0",
            Some("192.168.1.10:14564")
        ));
    }
}

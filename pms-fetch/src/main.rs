//! Fetches for the daemon (fetch.rs there), so that what comes from the internet is opened here rather than in it: the HTTPS,
//! Twitch's preview pictures and its channels' own, decoded, and speed demos, unzipped. The daemon gets back only plain pixels,
//! and bytes it asked for no more of than it can use. Sandboxed when the settings say, in the strictest kind (LPAC), and then with windows and
//! drawing (win32k) switched off too, which nothing here needs: a JPEG or a zip that took it over would find little to reach.
//!
//! It's told on stdin, a line at a time; first `agent <the user agent>`, and `brokered` if its connections through the proxy
//! are to come from the daemon (broker.rs: in its sandbox, it has no network of its own), then for each fetch:
//!
//!   <id> <head|get|start|post|jpeg|picture|download|lmp|stream> <seconds it may take> <redirects> <most bytes> <proxy, or -> <url>
//!
//! (a `post`'s body is what's after the url's `#`, sent as plain text; a `start` is a `get` that reads no more than the first
//! `most bytes` of what's there, however much there is, and lets the rest go; a `picture` is a `jpeg` that may be a PNG too; a
//! `stream` is a `download` handed over as it comes, from as far into the file as the number after the url's `#` says, if the
//! server will)
//!
//! and answers each on stdout, as it's done, with a line and then that many bytes:
//!
//!   <id> <HTTP status> <bytes that follow> <width> <height>
//!
//! (for `jpeg` and `picture`, the picture as 8-bit RGB, width by height; for `lmp`, a zip's one demo, unzipped; width and height are 0 for
//! anything but a picture), or `<id> failed <why>`. A
//! `download` says how far it's got as it goes, `<id> progress <bytes>`, every quarter of a megabyte. A `stream` that's 200 or
//! 206 says first where its bytes start in the whole file, `<id> from <offset>` (0 for a server that sends all of it), then hands
//! them over a quarter of a megabyte at a time, `<id> chunk <bytes that follow>` and the bytes, and ends with its answer with none
//! (`<id> <HTTP status> 0 0 0`). A redirect it wasn't to follow (more than it was allowed) comes back as its status, with where it
//! goes to as the bytes.
//!
//! `cancel <id>` says whoever asked for that fetch has given up on it: a `download` or a `stream` stops at its next piece, and is
//! `<id> failed given up on`, rather than go on fetching what nobody wants (a stream may take an hour). When
//! stdin closes, it ends. Brokered, it also asks for sockets on stdout, and is answered on stdin (broker.rs).
//!
//! `pms-fetch.exe relay` is something else: the relay in a sandboxed helper's container (relay.rs).

#![cfg_attr(not(test), windows_subsystem = "windows")]

mod broker;
mod relay;

use std::io::{BufRead, Write};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

/// The largest picture it'll decode, each way: Twitch's previews are 320 by 180, and a channel's own picture 300 by 300 at most.
const MOST_SIDE: u16 = 1920;
/// What a PNG's transparent parts are over, once it's plain RGB: a dark gray, as the taskbar's own dark is.
const UNDER: [u8; 3] = [0x20, 0x20, 0x20];
/// The most a PNG's decoder may set aside for itself (the pixels it hands back aren't counted in it, and are bounded by MOST_SIDE):
/// far more than a picture MOST_SIDE wide needs for its rows, and far less than a file made to ask for the lot could have it take.
const PNG_MOST: usize = 4 << 20;

/// What a fetch came to: its status, the bytes, and for a picture its size.
struct Got {
    status: u16,
    body: Vec<u8>,
    size: (u16, u16),
}

fn main() {
    // Tried by a version about to be switched to (pms's rehearsal.rs): it's here, and that's all.
    if std::env::args_os().nth(1).is_some_and(|a| a == "--rehearse") {
        std::process::exit(61);
    }
    if std::env::args().nth(1).as_deref() == Some("relay") {
        // What went wrong, for whoever started it to say.
        if let Err(e) = relay::serve() {
            let mut out = std::io::stdout();
            let _ = writeln!(out, "failed {e}");
            let _ = out.flush();
        }
        return;
    }
    let out = Arc::new(Mutex::new(std::io::stdout()));
    let mut how = How { user_agent: String::from("PimpMyShell"), brokered: None };
    for line in std::io::stdin().lock().lines().map_while(Result::ok) {
        if let Some(agent) = line.strip_prefix("agent ") {
            how.user_agent = agent.trim().to_string();
            continue;
        }
        if line == "brokered" {
            how.brokered = Some(out.clone());
            continue;
        }
        if let Some(rest) = line.strip_prefix("socket ") {
            broker::answered(rest);
            continue;
        }
        if let Some(id) = line.strip_prefix("cancel ") {
            give_up(id.trim());
            continue;
        }
        let (out, how) = (out.clone(), how.clone());
        // Known as going before the next line's read, which may be the one that gives up on it.
        let given_up = going(line.split(' ').next().unwrap_or("0"));
        // Each on a thread of its own: one that's slow holds up nobody else's.
        std::thread::spawn(move || {
            let mut words = line.splitn(7, ' ');
            let id = words.next().unwrap_or("0").to_string();
            let wanted = || if given_up.load(Ordering::Relaxed) { Err(GIVEN_UP.to_string()) } else { Ok(()) };
            let progress = |got: u64| {
                wanted()?;
                if let Ok(mut out) = out.lock() {
                    let _ = writeln!(out, "{id} progress {got}");
                    let _ = out.flush();
                }
                Ok(())
            };
            // A stream's: where it starts, and each piece as it comes.
            let streamed = |piece: Piece| {
                wanted()?;
                if let Ok(mut out) = out.lock() {
                    let _ = match piece {
                        Piece::From(at) => writeln!(out, "{id} from {at}"),
                        Piece::Bytes(bytes) => writeln!(out, "{id} chunk {}", bytes.len()).and_then(|()| out.write_all(bytes)),
                    };
                    let _ = out.flush();
                }
                Ok(())
            };
            let answer = asked(&mut words, &how, &progress, &streamed);
            gone(&given_up);
            let said = match answer {
                Ok(got) => {
                    let mut said = format!("{id} {} {} {} {}\n", got.status, got.body.len(), got.size.0, got.size.1).into_bytes();
                    said.extend_from_slice(&got.body);
                    said
                }
                Err(why) => format!("{id} failed {}\n", without_addresses(&why.replace(['\r', '\n'], " "))).into_bytes(),
            };
            if let Ok(mut out) = out.lock() {
                let _ = out.write_all(&said);
                let _ = out.flush();
            }
        });
    }
}

/// `text`, why a fetch failed, with each address in it cut to its host, and one that isn't the web's, or may have a login in it, left out
/// whole: it may go in the log, which has nothing in it of who's watched (Twitch's addresses do) or of the proxy. pms-twatch's net.rs
/// has the same.
fn without_addresses(text: &str) -> String {
    let cut = |word: &str| {
        let Some((before, rest)) = word.split_once("://") else { return word.to_string() };
        let scheme = before.rsplit(|c: char| !c.is_ascii_alphanumeric()).next().unwrap_or_default();
        let before = &before[..before.len() - scheme.len()];
        let host = rest.split(['/', '?', '#']).next().unwrap_or_default();
        if !matches!(scheme, "http" | "https") || rest.contains('@') {
            return format!("{before}(an address)");
        }
        format!("{before}{scheme}://{host}{}", if rest.len() > host.len() { "/…" } else { "" })
    };
    text.split(' ').map(cut).collect::<Vec<_>>().join(" ")
}

/// The fetches going, each by its id, with whether whoever asked for it has given up on it (`cancel <id>`).
static GOING: Mutex<Vec<(String, Arc<AtomicBool>)>> = Mutex::new(Vec::new());

/// What a fetch that's been given up on fails with.
const GIVEN_UP: &str = "given up on";

/// The fetch `id`'s going: whether it's been given up on, from now till it's `gone`.
fn going(id: &str) -> Arc<AtomicBool> {
    let given_up = Arc::new(AtomicBool::new(false));
    GOING.lock().unwrap_or_else(std::sync::PoisonError::into_inner).push((id.to_string(), given_up.clone()));
    given_up
}

/// The fetch `id` has been given up on, if it's still going.
fn give_up(id: &str) {
    for (_, given_up) in GOING.lock().unwrap_or_else(std::sync::PoisonError::into_inner).iter().filter(|(going, _)| going == id) {
        given_up.store(true, Ordering::Relaxed);
    }
}

/// The fetch that `going` said this of is over.
fn gone(given_up: &Arc<AtomicBool>) {
    GOING.lock().unwrap_or_else(std::sync::PoisonError::into_inner).retain(|(_, g)| !Arc::ptr_eq(g, given_up));
}

/// How it fetches: as whom, and whether connections through the proxy come from the daemon (and if they do, where to ask).
#[derive(Clone)]
struct How {
    user_agent: String,
    brokered: Option<Arc<Mutex<std::io::Stdout>>>,
}

/// What a stream hands over as it comes.
enum Piece<'a> {
    /// Where in the whole file its bytes start.
    From(u64),
    Bytes(&'a [u8]),
}

/// Does what the rest of a line asks. `progress` and `streamed` failing (it's been given up on) end it there.
fn asked<'a>(words: &mut impl Iterator<Item = &'a str>, how: &How, progress: &dyn Fn(u64) -> Result<(), String>, streamed: &dyn Fn(Piece) -> Result<(), String>) -> Result<Got, String> {
    let (Some(kind), Some(patience), Some(redirects), Some(most), Some(proxy), Some(url)) = (words.next(), words.next(), words.next(), words.next(), words.next(), words.next()) else {
        return Err("a line it doesn't understand".into());
    };
    let patience = Duration::from_secs(patience.parse().map_err(|_| "how long")?);
    let redirects: u32 = redirects.parse().map_err(|_| "how many redirects")?;
    let most: u64 = most.parse().map_err(|_| "how many bytes")?;
    let agent = agent(how, (proxy != "-").then_some(proxy))?;
    // How long it may take and how far it may be sent on are this fetch's own; the connection may be one from before.
    let connect = Some(Duration::from_secs(20).min(patience));
    let response = match kind {
        "head" => agent.head(url).config().max_redirects(redirects).timeout_connect(connect).timeout_global(Some(patience)).build().call(),
        "get" | "start" | "jpeg" | "picture" | "download" | "lmp" => agent.get(url).config().max_redirects(redirects).timeout_connect(connect).timeout_global(Some(patience)).build().call(),
        // What's after the `#` is the body: nothing of an address after its `#` is ever sent as one.
        "post" => {
            let (address, body) = url.split_once('#').unwrap_or((url, ""));
            agent.post(address).header("Content-Type", "text/plain").config().max_redirects(redirects).timeout_connect(connect).timeout_global(Some(patience)).build().send(body)
        }
        // From partway, if it's asked to: what's after the `#`, which is never sent.
        "stream" => {
            let (address, from) = stream_from(url)?;
            let request = agent.get(address);
            let request = if from > 0 { request.header("Range", format!("bytes={from}-")) } else { request };
            request.config().max_redirects(redirects).timeout_connect(connect).timeout_global(Some(patience)).build().call()
        }
        other => return Err(format!("{other}: not something it does")),
    }
    .map_err(|e| e.to_string())?;
    let status = response.status().as_u16();
    // A redirect it wasn't to follow: where to, for whoever asked to follow it (or not) themselves.
    if (300..400).contains(&status) {
        let location = response.headers().get("location").and_then(|l| l.to_str().ok()).unwrap_or_default();
        return Ok(Got { status, body: location.as_bytes().iter().copied().take(4096).collect(), size: (0, 0) });
    }
    if kind == "head" || status != 200 && (kind == "jpeg" || kind == "picture" || kind == "lmp") {
        return Ok(Got { status, body: Vec::new(), size: (0, 0) });
    }
    if kind == "download" {
        return Ok(Got { status, body: downloaded(response.into_body().into_reader(), most, progress)?, size: (0, 0) });
    }
    // Handed over as it comes: where it starts, which is where it was asked to only if the server says it is (206), and then
    // the bytes. None of one that's neither.
    if kind == "stream" {
        if status == 200 || status == 206 {
            let from = if status == 206 { range_start(response.headers().get("content-range").and_then(|r| r.to_str().ok())).unwrap_or(stream_from(url)?.1) } else { 0 };
            streamed(Piece::From(from))?;
            pieces(response.into_body().into_reader(), most, &|bytes| streamed(Piece::Bytes(bytes)))?;
        }
        return Ok(Got { status, body: Vec::new(), size: (0, 0) });
    }
    // Only how it starts: the rest isn't read, and its connection is let go with it.
    if kind == "start" {
        return Ok(Got { status, body: started(response.into_body().into_reader(), most)?, size: (0, 0) });
    }
    let body = response.into_body().with_config().limit(most).read_to_vec().map_err(|e| e.to_string())?;
    if kind == "get" || kind == "post" {
        return Ok(Got { status, body, size: (0, 0) });
    }
    if kind == "lmp" {
        return Ok(Got { status, body: demo_in(&body, most)?, size: (0, 0) });
    }
    let (rgb, size) = if kind == "picture" { pictured(&body)? } else { decoded(&body)? };
    Ok(Got { status, body: rgb, size })
}

/// The agents made so far, each with the way it goes (the proxy, its login and all, or none; and as whom): what's fetched the
/// same way again soon goes over the connection that's there, instead of a new one each time. A speed demo every few seconds
/// from the one archive is then one connection and one TLS handshake for the lot, which is less for its server to do.
/// Another way (another proxy, or another login on it, which is how Tor tells streams apart) is another agent, so nothing
/// ever shares a connection across them.
static AGENTS: Mutex<Vec<(Option<String>, String, ureq::Agent)>> = Mutex::new(Vec::new());
/// The most that are kept: every stream's login is a way of its own, and they come and go. Past this, all are let go.
const MOST_AGENTS: usize = 16;
/// How long a connection nothing's using is kept for the next fetch: longer than the wait between two demos can be.
const IDLE: Duration = Duration::from_secs(75);

/// What fetches: HTTPS only, nobody's certificates but its own, through `proxy` if there's one and never any other. Brokered,
/// through the proxy, its connections are the daemon's sockets (broker.rs), and names are never looked up here. The one that
/// went this way before, if there's one (`AGENTS`).
fn agent(how: &How, proxy: Option<&str>) -> Result<ureq::Agent, String> {
    let same = |(way, as_whom, _): &&(Option<String>, String, ureq::Agent)| way.as_deref() == proxy && *as_whom == how.user_agent;
    if let Some((.., agent)) = AGENTS.lock().ok().as_ref().and_then(|agents| agents.iter().find(same)) {
        return Ok(agent.clone());
    }
    let way = proxy.map(str::to_string);
    let tls = ureq::tls::TlsConfig::builder().root_certs(ureq::tls::RootCerts::WebPki).build();
    let proxy = proxy.map(|p| ureq::Proxy::new(p).map_err(|e| format!("the proxy: {e}"))).transpose()?;
    let brokered = how.brokered.clone().filter(|_| proxy.is_some());
    let config = ureq::Agent::config_builder()
        .https_only(true)
        .tls_config(tls)
        .max_redirects_will_error(false)
        .http_status_as_error(false)
        .user_agent(&how.user_agent)
        .max_idle_age(IDLE)
        .proxy(proxy)
        .build();
    let agent: ureq::Agent = match brokered {
        Some(out) => {
            use ureq::unversioned::transport::Connector;
            let connector = broker::Brokered { out }.chain(ureq::unversioned::transport::RustlsConnector::default());
            ureq::Agent::with_parts(config, connector, ureq::unversioned::resolver::DefaultResolver::default())
        }
        None => config.into(),
    };
    if let Ok(mut agents) = AGENTS.lock() {
        if agents.len() >= MOST_AGENTS {
            agents.clear();
        }
        agents.push((way, how.user_agent.clone(), agent.clone()));
    }
    Ok(agent)
}

/// What `reader` has, `most` bytes at most, saying how much has come every quarter of a megabyte (which failing ends it).
fn downloaded(mut reader: impl std::io::Read, most: u64, progress: &dyn Fn(u64) -> Result<(), String>) -> Result<Vec<u8>, String> {
    let mut bytes = Vec::new();
    let mut chunk = vec![0; 256 * 1024];
    loop {
        let n = reader.read(&mut chunk).map_err(|e| e.to_string())?;
        if n == 0 {
            return Ok(bytes);
        }
        bytes.extend_from_slice(&chunk[..n]);
        if bytes.len() as u64 > most {
            return Err("it's bigger than it should be".into());
        }
        progress(bytes.len() as u64)?;
    }
}

/// A stream's address, and how far into the file it's to start: the number after its `#`, if there is one.
fn stream_from(url: &str) -> Result<(&str, u64), String> {
    match url.split_once('#') {
        Some((address, from)) => Ok((address, from.parse().map_err(|_| "where to start from")?)),
        None => Ok((url, 0)),
    }
}

/// Where a 206's bytes start, as its Content-Range says (`bytes 1234-5678/9999`).
fn range_start(header: Option<&str>) -> Option<u64> {
    header?.trim().strip_prefix("bytes ")?.split('-').next()?.trim().parse().ok()
}

/// What `reader` has, `most` bytes at most, handed to `to` a quarter of a megabyte at a time as it comes (which failing ends
/// it), and not kept. Nothing past the most is handed over: the piece that goes past it isn't.
fn pieces(mut reader: impl std::io::Read, most: u64, to: &dyn Fn(&[u8]) -> Result<(), String>) -> Result<(), String> {
    let mut chunk = vec![0; 256 * 1024];
    let mut got = 0u64;
    loop {
        let n = reader.read(&mut chunk).map_err(|e| e.to_string())?;
        if n == 0 {
            return Ok(());
        }
        got += n as u64;
        if got > most {
            return Err("it's bigger than it should be".into());
        }
        to(&chunk[..n])?;
    }
}

/// How `reader`'s bytes start: the first `most` of them, or all there are if that's fewer. Nothing past them is read.
fn started(reader: impl std::io::Read, most: u64) -> Result<Vec<u8>, String> {
    use std::io::Read;
    let mut bytes = Vec::new();
    reader.take(most).read_to_end(&mut bytes).map_err(|e| e.to_string())?;
    Ok(bytes)
}

/// What a fault in what was fetched (rather than in fetching it) begins with, so that whoever asked knows it would be the same
/// every time: fetch.rs's `UNUSABLE`.
const UNUSABLE: &str = "unusable: ";

/// The one demo in a zip (a speed demo, as the archive keeps them: the .lmp and a .txt about it), unzipped: `most` bytes at the
/// most, whatever the zip says it is. A zip that isn't one, or hasn't exactly one demo in it, is UNUSABLE.
fn demo_in(zip: &[u8], most: u64) -> Result<Vec<u8>, String> {
    use std::io::Read;
    let unusable = |why: String| format!("{UNUSABLE}{why}");
    let mut archive = zip::ZipArchive::new(std::io::Cursor::new(zip)).map_err(|e| unusable(format!("the zip: {e}")))?;
    let demos: Vec<usize> = (0..archive.len()).filter(|i| archive.name_for_index(*i).is_some_and(|n| n.is_ok_and(|n| n.to_ascii_lowercase().ends_with(".lmp")))).collect();
    let [at] = demos[..] else { return Err(unusable(format!("a zip with {} demos in it, not one", demos.len()))) };
    let file = archive.by_index(at).map_err(|e| unusable(format!("the zip: {e}")))?;
    if file.size() > most {
        return Err(unusable("a demo bigger than it should be".into()));
    }
    let mut bytes = Vec::new();
    file.take(most + 1).read_to_end(&mut bytes).map_err(|e| unusable(format!("the zip: {e}")))?;
    if bytes.len() as u64 > most {
        return Err(unusable("a demo bigger than it says".into()));
    }
    Ok(bytes)
}

/// A JPEG, as 8-bit RGB, and its size: no bigger than MOST_SIDE each way.
fn decoded(bytes: &[u8]) -> Result<(Vec<u8>, (u16, u16)), String> {
    let mut decoder = jpeg_decoder::Decoder::new(bytes);
    decoder.read_info().map_err(|e| e.to_string())?;
    let info = decoder.info().ok_or("no size")?;
    if info.width == 0 || info.height == 0 || info.width > MOST_SIDE || info.height > MOST_SIDE {
        return Err(format!("a picture {} by {}", info.width, info.height));
    }
    decoder.set_max_decoding_buffer_size(usize::from(MOST_SIDE) * usize::from(MOST_SIDE) * 4);
    let pixels = decoder.decode().map_err(|e| e.to_string())?;
    let rgb = match info.pixel_format {
        jpeg_decoder::PixelFormat::RGB24 => pixels,
        jpeg_decoder::PixelFormat::L8 => pixels.iter().flat_map(|v| [*v; 3]).collect(),
        other => return Err(format!("a picture in {other:?}")),
    };
    if rgb.len() != usize::from(info.width) * usize::from(info.height) * 3 {
        return Err("a picture that isn't the size it says".into());
    }
    Ok((rgb, (info.width, info.height)))
}

/// A picture that's a PNG or a JPEG, told apart by how it starts, as 8-bit RGB, and its size: no bigger than MOST_SIDE each way.
fn pictured(bytes: &[u8]) -> Result<(Vec<u8>, (u16, u16)), String> {
    if bytes.starts_with(b"\x89PNG\r\n\x1a\n") {
        unpacked(bytes)
    } else if bytes.starts_with(b"\xff\xd8") {
        decoded(bytes)
    } else {
        Err("a picture that's neither a PNG nor a JPEG".into())
    }
}

/// A PNG, as 8-bit RGB, and its size: no bigger than MOST_SIDE each way. What's transparent in it is over UNDER; of one that
/// moves, it's the first picture. Its decoder may set aside no more than PNG_MOST, whatever the file says is in it.
fn unpacked(bytes: &[u8]) -> Result<(Vec<u8>, (u16, u16)), String> {
    let mut decoder = png::Decoder::new_with_limits(std::io::Cursor::new(bytes), png::Limits { bytes: PNG_MOST });
    // A palette, fewer or more than 8 bits, a color that stands for clear: all as 8 bits a sample, gray or RGB, with alpha or not.
    decoder.set_transformations(png::Transformations::normalize_to_color8());
    // Nothing here wants its words or its color profile, and both can be made to unpack to a great deal.
    decoder.set_ignore_text_chunk(true);
    decoder.set_ignore_iccp_chunk(true);
    let mut reader = decoder.read_info().map_err(|e| e.to_string())?;
    let (width, height) = reader.info().size();
    if width == 0 || height == 0 || width > u32::from(MOST_SIDE) || height > u32::from(MOST_SIDE) {
        return Err(format!("a picture {width} by {height}"));
    }
    let (color, depth) = reader.output_color_type();
    let samples = match color {
        png::ColorType::Grayscale => 1,
        png::ColorType::GrayscaleAlpha => 2,
        png::ColorType::Rgb => 3,
        png::ColorType::Rgba => 4,
        png::ColorType::Indexed => return Err("a picture still in its palette".into()),
    };
    let pixels = width as usize * height as usize;
    if depth != png::BitDepth::Eight || reader.output_buffer_size() != Some(pixels * samples) {
        return Err("a picture that isn't the size it says".into());
    }
    let mut raw = vec![0; pixels * samples];
    let frame = reader.next_frame(&mut raw).map_err(|e| e.to_string())?;
    if (frame.width, frame.height) != (width, height) {
        return Err("a picture whose first frame is only a part of it".into());
    }
    let over = |v: u8, a: u8, under: u8| ((u32::from(v) * u32::from(a) + u32::from(under) * (255 - u32::from(a)) + 127) / 255) as u8;
    let mut rgb = Vec::with_capacity(pixels * 3);
    for p in raw.chunks_exact(samples) {
        rgb.extend_from_slice(&match *p {
            [v] => [v; 3],
            [v, a] => UNDER.map(|under| over(v, a, under)),
            [r, g, b] => [r, g, b],
            [r, g, b, a] => [over(r, a, UNDER[0]), over(g, a, UNDER[1]), over(b, a, UNDER[2])],
            _ => UNDER,
        });
    }
    Ok((rgb, (width as u16, height as u16)))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A PNG of `width` by `height`, of `color` at `depth`, from `data`; with its palette and how clear each of its colors is, if
    /// it has one.
    fn png_of(width: u32, height: u32, color: png::ColorType, depth: png::BitDepth, data: &[u8], palette: Option<(&[u8], &[u8])>) -> Vec<u8> {
        let mut out = Vec::new();
        let mut encoder = png::Encoder::new(&mut out, width, height);
        encoder.set_color(color);
        encoder.set_depth(depth);
        if let Some((palette, clear)) = palette {
            encoder.set_palette(palette.to_vec());
            encoder.set_trns(clear.to_vec());
        }
        encoder.write_header().and_then(|mut w| w.write_image_data(data)).unwrap();
        out
    }

    #[test]
    fn a_picture_is_told_by_how_it_starts_and_comes_back_as_plain_rgb() {
        use png::{BitDepth::*, ColorType::*};
        let rgb = [10u8, 20, 30, 40, 50, 60, 70, 80, 90, 100, 110, 120];
        assert_eq!(pictured(&png_of(2, 2, Rgb, Eight, &rgb, None)).unwrap(), (rgb.to_vec(), (2, 2)));
        // What's clear shows the dark under it, what's solid itself, and half of each is half way.
        let rgba = [255u8, 0, 0, 255, 255, 255, 255, 0, 255, 255, 255, 128, 0, 0, 0, 255];
        let flat = pictured(&png_of(2, 2, Rgba, Eight, &rgba, None)).unwrap().0;
        assert_eq!(flat[..6], [255, 0, 0, UNDER[0], UNDER[1], UNDER[2]]);
        assert!((140..=146).contains(&flat[6]), "half white over the dark: {}", flat[6]);
        assert_eq!(flat[9..], [0, 0, 0]);
        // Gray, gray with alpha, 16 bits, and a palette with a clear color: all 8-bit RGB.
        assert_eq!(pictured(&png_of(2, 1, Grayscale, Eight, &[0, 200], None)).unwrap().0, [0, 0, 0, 200, 200, 200]);
        assert_eq!(pictured(&png_of(1, 1, GrayscaleAlpha, Eight, &[200, 0], None)).unwrap().0, UNDER);
        assert_eq!(pictured(&png_of(1, 1, Rgb, Sixteen, &[0xff, 0xff, 0x80, 0x00, 0, 0], None)).unwrap().0, [0xff, 0x80, 0]);
        let palette = png_of(2, 1, Indexed, Eight, &[0, 1], Some((&[9, 8, 7, 1, 2, 3], &[255, 0])));
        assert_eq!(pictured(&palette).unwrap().0, [9, 8, 7, UNDER[0], UNDER[1], UNDER[2]]);
        // A JPEG still goes the JPEG's way, and what's neither is refused.
        assert!(pictured(b"\xff\xd8\xff\xe0 not really").is_err());
        assert!(pictured(b"GIF89a").is_err_and(|e| e.contains("neither")));
        assert!(pictured(b"").is_err());
    }

    #[test]
    fn a_png_made_to_be_trouble_is_refused() {
        use png::{BitDepth::*, ColorType::*};
        // Bigger than it may be, either way: refused by what its header says, before anything's set aside for its pixels.
        let side = u32::from(MOST_SIDE) + 1;
        assert!(pictured(&png_of(side, 1, Grayscale, Eight, &vec![0; side as usize], None)).is_err_and(|e| e.starts_with("a picture ")));
        assert!(pictured(&png_of(1, side, Grayscale, Eight, &vec![0; side as usize], None)).is_err());
        // A header that says four thousand million pixels each way, with next to nothing after it.
        let mut huge = png_of(1, 1, Rgb, Eight, &[1, 2, 3], None);
        huge[16..24].copy_from_slice(&[0x7f, 0xff, 0xff, 0xff, 0x7f, 0xff, 0xff, 0xff]);
        assert!(pictured(&huge).is_err());
        // Cut short, or with nothing where its pixels should be.
        let whole = png_of(8, 8, Rgb, Eight, &[7; 192], None);
        assert!(pictured(&whole[..whole.len() / 2]).is_err());
        assert!(pictured(&whole[..8]).is_err());
        // As big as it may be is fine.
        let most = u32::from(MOST_SIDE);
        assert_eq!(pictured(&png_of(most, 2, Grayscale, Eight, &vec![5; most as usize * 2], None)).unwrap().1, (MOST_SIDE, 2));
    }

    #[test]
    fn a_start_is_no_more_than_was_asked_for() {
        assert_eq!(started(&[7u8; 1000][..], 100).unwrap().len(), 100);
        assert_eq!(started(&[7u8; 50][..], 100).unwrap().len(), 50, "all of what's shorter");
        // What's past the start is never read: a reader that fails there is never asked.
        struct Fails(usize);
        impl std::io::Read for Fails {
            fn read(&mut self, into: &mut [u8]) -> std::io::Result<usize> {
                if self.0 == 0 {
                    return Err(std::io::Error::other("read past the start"));
                }
                let n = into.len().min(self.0);
                self.0 -= n;
                into[..n].fill(1);
                Ok(n)
            }
        }
        assert_eq!(started(Fails(64), 64).unwrap().len(), 64);
        assert!(started(Fails(64), 65).is_err());
    }

    #[test]
    fn what_isnt_a_jpeg_is_refused() {
        assert!(decoded(b"").is_err());
        assert!(decoded(b"\xff\xd8\xff\xe0 not really").is_err());
    }

    #[test]
    fn a_line_it_doesnt_understand_is_said_to_be() {
        let how = How { user_agent: "test".into(), brokered: None };
        assert!(asked(&mut "get 10".split(' '), &how, &|_| Ok(()), &|_| Ok(())).is_err());
        assert!(asked(&mut "post 10 0 100 - https://example.invalid/".split(' '), &how, &|_| Ok(()), &|_| Ok(())).is_err());
        assert!(asked(&mut "stream 10 0 100 - https://example.invalid/#half".split(' '), &how, &|_| Ok(()), &|_| Ok(())).is_err_and(|e| e.contains("start from")));
    }

    #[test]
    fn a_stream_starts_where_its_asked_to_and_comes_in_pieces() {
        assert_eq!(stream_from("https://example.invalid/a.zip").unwrap(), ("https://example.invalid/a.zip", 0));
        assert_eq!(stream_from("https://example.invalid/a.zip#1234").unwrap(), ("https://example.invalid/a.zip", 1234));
        assert_eq!(range_start(Some("bytes 1234-131554620/131554621")), Some(1234));
        assert_eq!(range_start(Some("bytes */131554621")), None);
        assert_eq!(range_start(None), None);
        let got = std::cell::RefCell::new(Vec::new());
        let data: Vec<u8> = (0..600_000u32).map(|i| i as u8).collect();
        let take = |b: &[u8]| {
            got.borrow_mut().push(b.len());
            Ok(())
        };
        pieces(&data[..], 600_000, &take).unwrap();
        assert_eq!(got.borrow().iter().sum::<usize>(), 600_000);
        assert!(got.borrow().iter().all(|n| *n <= 256 * 1024), "a quarter of a megabyte at most: {:?}", got.borrow());
        // One more than it may be: it fails, and what it handed over is no more than the most (as fetch.rs, which goes by the
        // same most, takes it: anything past it would be the helper's not listened to any more, for every fetch).
        got.borrow_mut().clear();
        assert!(pieces(&data[..], 599_999, &take).is_err());
        assert!(got.borrow().iter().sum::<usize>() <= 599_999, "{:?}", got.borrow());
    }

    #[test]
    fn why_a_fetch_failed_is_said_without_the_address_but_for_its_host() {
        assert_eq!(without_addresses("configured for https only: http://a.example/api/channel/hls/crab.m3u8?token=1"), "configured for https only: http://a.example/…");
        assert_eq!(without_addresses("the proxy: socks5h://crab:secret@127.0.0.1:9050 isn't one"), "the proxy: (an address) isn't one");
        assert_eq!(without_addresses("(https://crab:secret@a.example/x) and https://b.example"), "((an address) and https://b.example");
        assert_eq!(without_addresses("unusable: a zip with 2 demos in it, not one"), "unusable: a zip with 2 demos in it, not one");
    }

    /// A fetch given up on (`cancel <id>`) stops at its next piece; another isn't, and one that's over is no longer going.
    #[test]
    fn a_fetch_given_up_on_stops_at_its_next_piece() {
        let (mine, other) = (going("41"), going("42"));
        let data = vec![1u8; 600_000];
        let pieces_of = |given_up: &AtomicBool| {
            let got = std::cell::Cell::new(0);
            let said = pieces(&data[..], 600_000, &|b| {
                if given_up.load(Ordering::Relaxed) {
                    return Err(GIVEN_UP.to_string());
                }
                got.set(got.get() + b.len());
                give_up("41");
                Ok(())
            });
            (said, got.get())
        };
        let (said, got) = pieces_of(&mine);
        assert_eq!((said, got), (Err(GIVEN_UP.to_string()), 256 * 1024), "the first piece, and no more");
        assert!(!other.load(Ordering::Relaxed));
        gone(&mine);
        gone(&other);
        assert!(!GOING.lock().unwrap().iter().any(|(id, _)| id == "41" || id == "42"));
        give_up("41");
    }

    #[test]
    fn a_download_stops_at_the_most_and_says_how_far_it_got() {
        let said = std::cell::Cell::new(0);
        let told = |got| {
            said.set(got);
            Ok(())
        };
        assert_eq!(downloaded(&[7u8; 1000][..], 1000, &told).unwrap().len(), 1000);
        assert_eq!(said.get(), 1000);
        assert!(downloaded(&[7u8; 1001][..], 1000, &|_| Ok(())).is_err());
        assert!(downloaded(&[7u8; 1000][..], 1000, &|_| Err(GIVEN_UP.to_string())).is_err_and(|e| e == GIVEN_UP), "given up on");
    }

    /// A zip of the files given, deflated.
    fn zipped(files: &[(&str, &[u8])]) -> Vec<u8> {
        let mut zip = zip::ZipWriter::new(std::io::Cursor::new(Vec::new()));
        for (name, bytes) in files {
            zip.start_file(*name, zip::write::SimpleFileOptions::default().compression_method(zip::CompressionMethod::Deflated)).unwrap();
            zip.write_all(bytes).unwrap();
        }
        zip.finish().unwrap().into_inner()
    }

    #[test]
    fn a_zips_one_demo_comes_out_and_nothing_else_does() {
        let demo = [109u8, 3, 1, 2, 0, 0, 0, 0, 0, 1, 0, 0, 0, 0x80];
        let zip = zipped(&[("e1m2-021.txt", b"Player: someone"), ("E1M2-021.LMP", &demo)]);
        assert_eq!(demo_in(&zip, 1000).unwrap(), demo);
        assert!(demo_in(&zip, 10).is_err_and(|e| e.starts_with(UNUSABLE)), "bigger than it may be, every time");
        assert!(demo_in(&zipped(&[("a.lmp", &demo), ("b.lmp", &demo)]), 1000).is_err(), "two demos");
        assert!(demo_in(&zipped(&[("notes.txt", b"none")]), 1000).is_err(), "no demo");
        assert!(demo_in(b"not a zip", 1000).is_err());
        // A demo that unzips to far more than it was zipped as stops at the most.
        assert!(demo_in(&zipped(&[("big.lmp", &vec![0u8; 1 << 20])]), 4096).is_err());
    }
}

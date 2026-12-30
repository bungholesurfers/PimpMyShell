//! The player Windows has: MediaPlayer, fed by its AdaptiveMediaSource, which fetches the stream and picks among its
//! renditions as the network allows; each frame handed over with CopyFrameToVideoSurface, onto a texture Windows makes and
//! does away with every frame.

use std::io::BufRead;
use std::sync::atomic::Ordering;
use std::sync::{Arc, Mutex};

use windows::Foundation::{IClosable, IClosable_Impl, IReference, PropertyValue, TypedEventHandler, Uri};
use windows::Media::Core::MediaSource;
use windows::Media::MediaPlaybackType;
use windows::Media::Playback::{IMediaPlaybackSource, MediaPlaybackSession, MediaPlaybackState, MediaPlayer, MediaPlayerFailedEventArgs};
use windows::Media::Streaming::Adaptive::{AdaptiveMediaSource, AdaptiveMediaSourceCreationStatus, AdaptiveMediaSourceDownloadCompletedEventArgs, AdaptiveMediaSourcePlaybackBitrateChangedEventArgs};
use windows::Storage::Streams::DataWriter;
use windows::Web::Http::Filters::{IHttpFilter, IHttpFilter_Impl};
use windows::Web::Http::{HttpBufferContent, HttpClient, HttpMethod, HttpProgress, HttpRequestMessage, HttpResponseMessage, HttpStatusCode};
use windows_core::{HRESULT, HSTRING, IInspectable, Interface, Ref, implement};
use windows_future::IAsyncOperationWithProgress;

use crate::fade::Fade;
use crate::frames::{DIRECT, FPS, Frames};
use crate::{R, say, w};

fn bits(v: u32) -> R<Option<IReference<u32>>> {
    if v == 0 {
        return Ok(None);
    }
    Ok(Some(PropertyValue::CreateUInt32(v).map_err(w)?.cast().map_err(w)?))
}

/// In Windows' media controls, or not. Both have to say so: the player's own handling puts it there, and the controls it has
/// would stay there without it.
fn media(player: &MediaPlayer, on: bool) -> R<()> {
    player.CommandManager().map_err(w)?.SetIsEnabled(on).map_err(w)?;
    player.SystemMediaTransportControls().map_err(w)?.SetIsEnabled(on).map_err(w)
}

/// What the media controls call it.
fn title(player: &MediaPlayer, words: &str) -> R<()> {
    let shown = player.SystemMediaTransportControls().map_err(w)?.DisplayUpdater().map_err(w)?;
    shown.SetType(MediaPlaybackType::Video).map_err(w)?;
    shown.VideoProperties().map_err(w)?.SetTitle(&HSTRING::from(words)).map_err(w)?;
    shown.Update().map_err(w)
}

/// Its sound comes, once it's playing, or goes, and is off once it has (fade.rs).
fn fades(player: &MediaPlayer, fade: &Arc<Fade>, on: bool) -> R<()> {
    let _hands = fade.hands.lock();
    let turn = fade.ask(on);
    if on {
        player.SetVolume(fade.loudness()).map_err(w)?;
        player.SetIsMuted(false).map_err(w)?;
    }
    let (theirs, theirs_fade) = (player.clone(), fade.clone());
    let work = move || {
        let playing = || theirs.PlaybackSession().and_then(|s| s.PlaybackState()).is_ok_and(|s| s == MediaPlaybackState::Playing);
        let done = theirs_fade.follow(
            turn,
            |v| {
                let _ = theirs.SetVolume(v);
            },
            playing,
            || false,
        );
        let _hands = theirs_fade.hands.lock();
        if done && !on && !theirs_fade.is_past(turn) {
            let _ = theirs.SetIsMuted(true);
        }
    };
    std::thread::Builder::new().name("twatch-fade".into()).spawn(work).map(|_| ()).map_err(|e| e.to_string())
}

/// What comes in on stdin, until it closes.
fn listen(player: &MediaPlayer, source: &AdaptiveMediaSource) {
    let fade = Arc::new(Fade::new());
    for line in std::io::stdin().lock().lines() {
        let Ok(line) = line else { break };
        let (word, words) = line.split_once(' ').unwrap_or((line.as_str(), ""));
        let value: u32 = words.trim().parse().unwrap_or(0);
        let done = match word {
            "media" => media(player, value != 0),
            "title" => title(player, words.trim()),
            "cap" => bits(value).and_then(|v| source.SetDesiredMaxBitrate(v.as_ref()).map_err(w)),
            "floor" => bits(value).and_then(|v| source.SetDesiredMinBitrate(v.as_ref()).map_err(w)),
            "mute" if (value == 0) == fade.is_on() => Ok(()),
            "mute" => fades(player, &fade, value == 0),
            "volume" => {
                fade.set_volume(value);
                player.SetVolume(fade.loudness()).map_err(w)
            }
            "video" => player.SetIsVideoFrameServerEnabled(value != 0).map_err(w),
            "fps" => {
                FPS.store(value, Ordering::Relaxed);
                Ok(())
            }
            "direct" => {
                DIRECT.store(value != 0, Ordering::Relaxed);
                Ok(())
            }
            _ => Ok(()),
        };
        if let Err(e) = done {
            say(&format!("note {word}: {e}"));
        }
    }
}

/// Windows' player's HTTP, when there's a proxy: the only filter its HTTP client has, so every request it makes comes here, and
/// is made through the proxy, by `ureq`. There's nothing beneath it: Windows' own HTTP stack is never asked to send one.
#[implement(IHttpFilter, IClosable)]
struct ByProxy(ureq::Agent);

impl IClosable_Impl for ByProxy_Impl {
    fn Close(&self) -> windows_core::Result<()> {
        Ok(())
    }
}

impl IHttpFilter_Impl for ByProxy_Impl {
    fn SendRequestAsync(&self, request: Ref<HttpRequestMessage>) -> windows_core::Result<IAsyncOperationWithProgress<HttpResponseMessage, HttpProgress>> {
        let request = request.ok()?.clone();
        let agent = self.0.clone();
        Ok(IAsyncOperationWithProgress::spawn(move || {
            answer(&agent, &request).map_err(|e| {
                say(&format!("note fetch: {e}"));
                // A failure as Windows' own HTTP would have had one (ERROR_INTERNET_CONNECTION_RESET): it tries again, or gives
                // up, as it would.
                windows_core::Error::new(HRESULT(0x8007_2EFD_u32 as i32), e)
            })
        }))
    }
}

/// What `request` gets, asked for through `agent`: GET and HEAD, all Windows' player asks, with the range it wants.
fn answer(agent: &ureq::Agent, request: &HttpRequestMessage) -> R<HttpResponseMessage> {
    let method = request.Method().map_err(w)?.Method().map_err(w)?.to_string();
    let url = request.RequestUri().map_err(w)?.AbsoluteUri().map_err(w)?.to_string();
    crate::net::allowed(&url)?;
    let mut sent = match method.as_str() {
        "GET" => agent.get(&url),
        "HEAD" => agent.head(&url),
        other => return Err(format!("{other}: not something it's ever asked for")),
    };
    let asked = request.Headers().map_err(w)?;
    for name in ["Range", "Accept"] {
        let key = HSTRING::from(name);
        if asked.HasKey(&key).unwrap_or(false) {
            sent = sent.header(name, &asked.Lookup(&key).map_err(w)?.to_string());
        }
    }
    let response = sent.call().map_err(|e| e.to_string())?;
    let status = response.status().as_u16();
    let landed = ureq::ResponseExt::get_uri(&response).to_string();
    let headers: Vec<(String, String)> = response.headers().iter().filter_map(|(k, v)| Some((k.as_str().to_ascii_lowercase(), v.to_str().ok()?.to_string()))).collect();
    let body = if method == "HEAD" { Vec::new() } else { crate::net::whole(response.into_body().with_config().limit(64 << 20).reader()).map_err(|e| e.to_string())? };

    let answer = HttpResponseMessage::Create(HttpStatusCode(i32::from(status))).map_err(w)?;
    let content = HttpBufferContent::CreateFromBuffer(&buffer(&body)?).map_err(w)?;
    let (headers_of_content, headers_of_answer) = (content.Headers().map_err(w)?, answer.Headers().map_err(w)?);
    for (name, value) in headers {
        // The length is the body's own, and what the connection was is nothing to do with it.
        if matches!(name.as_str(), "content-length" | "transfer-encoding" | "connection" | "keep-alive") {
            continue;
        }
        let (name, value) = (HSTRING::from(name.as_str()), HSTRING::from(value));
        if name.to_string().starts_with("content-") || name == "expires" || name == "last-modified" {
            let _ = headers_of_content.TryAppendWithoutValidation(&name, &value);
        } else {
            let _ = headers_of_answer.TryAppendWithoutValidation(&name, &value);
        }
    }
    answer.SetContent(&content).map_err(w)?;
    // Where it was redirected to is where what's in it is relative to, as it would be had Windows followed the redirect.
    let asked_for = if landed == url { request.clone() } else { HttpRequestMessage::Create(&HttpMethod::Get().map_err(w)?, &Uri::CreateUri(&HSTRING::from(landed)).map_err(w)?).map_err(w)? };
    answer.SetRequestMessage(&asked_for).map_err(w)?;
    Ok(answer)
}

/// The bytes, as something WinRT can read.
fn buffer(bytes: &[u8]) -> R<windows::Storage::Streams::IBuffer> {
    let writer = DataWriter::new().map_err(w)?;
    writer.WriteBytes(bytes).map_err(w)?;
    writer.DetachBuffer().map_err(w)
}

/// Plays `url` (through `proxy`, if there's one), between `cap` and `floor` bits a second, onto `frames`, until stdin closes.
pub(crate) fn play(url: &str, proxy: Option<String>, cap: u32, floor: u32, frames: Arc<Mutex<Frames>>) -> R<()> {
    let uri = Uri::CreateUri(&HSTRING::from(url)).map_err(w)?;
    let by_windows = proxy.is_none();
    let made = match proxy {
        Some(proxy) => {
            let filter: IHttpFilter = ByProxy(crate::net::proxied(&proxy)?).into();
            AdaptiveMediaSource::CreateFromUriWithDownloaderAsync(&uri, &HttpClient::Create(&filter).map_err(w)?)
        }
        None => AdaptiveMediaSource::CreateFromUriAsync(&uri),
    }
    .map_err(w)?
    .join()
    .map_err(w)?;
    let status = made.Status().map_err(w)?;
    if status != AdaptiveMediaSourceCreationStatus::Success {
        return Err(format!("the stream wouldn't open ({})", status.0));
    }
    let source = made.MediaSource().map_err(w)?;
    source.SetDesiredMaxBitrate(bits(cap)?.as_ref()).map_err(w)?;
    source.SetDesiredMinBitrate(bits(floor)?.as_ref()).map_err(w)?;
    // Left alone it starts at the bottom and climbs for half a minute.
    if cap != 0 {
        let available = source.AvailableBitrates().map_err(w)?;
        if available.into_iter().any(|rate| rate == cap) {
            source.SetInitialBitrate(cap).map_err(w)?;
        }
    }
    source
        .PlaybackBitrateChanged(&TypedEventHandler::<AdaptiveMediaSource, AdaptiveMediaSourcePlaybackBitrateChangedEventArgs>::new(|_, args| {
            if let Some(args) = args.as_ref() {
                say(&format!("rate {}", args.NewValue()?));
            }
            Ok(())
        }))
        .map_err(w)?;

    // What Windows fetches itself is counted as it says; through the proxy, it's counted as it comes (`answer`).
    if by_windows {
        source
            .DownloadCompleted(&TypedEventHandler::<AdaptiveMediaSource, AdaptiveMediaSourceDownloadCompletedEventArgs>::new(|_, args| {
                if let Some(args) = args.as_ref() {
                    crate::net::came(args.Statistics()?.ContentBytesReceivedCount()?);
                }
                Ok(())
            }))
            .map_err(w)?;
    }

    let player = MediaPlayer::new().map_err(w)?;
    player.SetIsVideoFrameServerEnabled(true).map_err(w)?;
    player.SetIsMuted(true).map_err(w)?;
    player.SetRealTimePlayback(true).map_err(w)?;
    player.SetAutoPlay(true).map_err(w)?;
    media(&player, false)?;
    let taking = frames.clone();
    player
        .VideoFrameAvailable(&TypedEventHandler::<MediaPlayer, IInspectable>::new(move |player, _| {
            if let (Some(player), Ok(mut frames)) = (player.as_ref(), taking.lock())
                && let Err(e) = frames.take(|t| player.CopyFrameToVideoSurface(&t.surface).map_err(w))
            {
                say(&format!("note frame: {e}"));
            }
            Ok(())
        }))
        .map_err(w)?;
    player
        .MediaFailed(&TypedEventHandler::<MediaPlayer, MediaPlayerFailedEventArgs>::new(|_, args| {
            let why = args.as_ref().and_then(|a| a.ErrorMessage().ok()).map_or_else(String::new, |m| m.to_string());
            say(&format!("failed {}", why.replace(['\r', '\n'], " ")));
            Ok(())
        }))
        .map_err(w)?;
    player
        .MediaEnded(&TypedEventHandler::<MediaPlayer, IInspectable>::new(|_, _| {
            say("ended");
            Ok(())
        }))
        .map_err(w)?;
    let session = player.PlaybackSession().map_err(w)?;
    let playing = source.clone();
    session
        .PlaybackStateChanged(&TypedEventHandler::<MediaPlaybackSession, IInspectable>::new(move |session, _| {
            if let Some(session) = session.as_ref() {
                match session.PlaybackState()? {
                    MediaPlaybackState::Playing => {
                        say(&format!("playing {} {}", session.NaturalVideoWidth()?, session.NaturalVideoHeight()?));
                        // It only says when the rate changes, so this is the first anyone hears of it.
                        say(&format!("rate {}", playing.CurrentPlaybackBitrate()?));
                    }
                    MediaPlaybackState::Buffering => say("buffering"),
                    _ => {}
                }
            }
            Ok(())
        }))
        .map_err(w)?;
    player.SetSource(&MediaSource::CreateFromAdaptiveMediaSource(&source).map_err(w)?.cast::<IMediaPlaybackSource>().map_err(w)?).map_err(w)?;
    listen(&player, &source);
    let _ = player.Close();
    Ok(())
}

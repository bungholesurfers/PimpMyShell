//! Twitch's HLS playlists, read: the master playlist's renditions, and a rendition's media playlist, its segments one after
//! another with their numbers. Twitch gives every rendition of a stream the same numbers and times, so going from one to
//! another at a segment is seamless.
//!
//! Twitch sends two kinds: segments of MPEG-TS (version 3), or fragmented MP4 (version 6, with an init segment named by
//! `EXT-X-MAP` that each rendition has its own of).
//!
//! Ads are stitched into the playlist in the stream's place, as captures of them show. A break
//! is announced by an `EXT-X-DATERANGE` of class `twitch-stitched-ad`, one for each ad in it; its segments are titled
//! `Amazon|...` rather than `live`, have times of their own (so `EXT-X-DISCONTINUITY` before each ad and before the stream
//! comes back) and can be a fraction of a second long. A stream that starts with one has nothing but the ad's segments in
//! its playlist, numbered from 0, one more each time it's looked at. `EXT-X-MEDIA-SEQUENCE` counts the ads' segments too, and
//! is the playlist's own: what says where a segment is in the stream is its `EXT-X-PROGRAM-DATE-TIME`.

/// A rendition of the stream, with a picture: audio-only ones are left out.
#[derive(Clone, Debug, PartialEq)]
pub struct Variant {
    /// Bits a second, as the master playlist says: what the daemon's told and tells, `rate` and `cap`.
    pub bandwidth: u32,
    pub width: u32,
    pub height: u32,
    /// Its formats, as an RFC 6381 list: what MSE is told it'll be given.
    pub codecs: String,
    /// As the master playlist says (`FRAME-RATE`); 30 where it doesn't.
    pub frames_a_second: f32,
    pub url: String,
}

/// The renditions in `master`, lowest bandwidth first, their addresses made whole against `base` (the master's own).
pub fn variants(master: &str, base: &str) -> Vec<Variant> {
    let mut out = Vec::new();
    let mut lines = master.lines().map(str::trim);
    while let Some(line) = lines.next() {
        let Some(tags) = line.strip_prefix("#EXT-X-STREAM-INF:") else { continue };
        let Some(url) = lines.by_ref().find(|l| !l.is_empty() && !l.starts_with('#')) else { break };
        let bandwidth = attribute(tags, "BANDWIDTH").and_then(|b| b.parse().ok());
        let size = attribute(tags, "RESOLUTION").and_then(|r| r.split_once('x')).and_then(|(w, h)| Some((w.parse().ok()?, h.parse().ok()?)));
        if let (Some(bandwidth), Some((width, height))) = (bandwidth, size) {
            let codecs = attribute(tags, "CODECS").unwrap_or("avc1.4D401F,mp4a.40.2").to_string();
            let frames_a_second = attribute(tags, "FRAME-RATE").and_then(|f| f.parse().ok()).filter(|f: &f32| *f > 0.0 && f.is_finite()).unwrap_or(30.0);
            out.push(Variant { bandwidth, width, height, codecs, frames_a_second, url: resolve(base, url) });
        }
    }
    out.sort_by_key(|v| v.bandwidth);
    out
}

/// A rendition's media playlist, as it is now.
#[derive(Clone, Debug, PartialEq, Default)]
pub struct Media {
    /// The longest a segment may be, in seconds.
    pub target: f32,
    pub segments: Vec<Segment>,
    /// It's over: nothing more will come.
    pub ended: bool,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Segment {
    pub sequence: u64,
    /// In seconds.
    pub duration: f32,
    pub url: String,
    /// The fragmented MP4 init segment it needs, if it's MP4.
    pub map: Option<String>,
    /// Its times don't follow on from the segment before's.
    pub discontinuity: bool,
    /// One of an ad break's.
    pub ad: bool,
    /// When it starts, in seconds since 1970, if the playlist says (`EXT-X-PROGRAM-DATE-TIME`).
    pub date: Option<f64>,
}

/// What `text` says, its addresses made whole against `base`. None if it isn't a media playlist.
pub fn media(text: &str, base: &str) -> Option<Media> {
    if !text.trim_start().starts_with("#EXTM3U") {
        return None;
    }
    let mut out = Media { target: 2.0, ..Media::default() };
    let (mut sequence, mut map, mut duration, mut title, mut discontinuity, mut ad_break, mut date) = (0u64, None, None::<f32>, String::new(), false, false, None::<f64>);
    for line in text.lines().map(str::trim) {
        if let Some(n) = line.strip_prefix("#EXT-X-MEDIA-SEQUENCE:") {
            sequence = n.trim().parse().unwrap_or(0);
        } else if let Some(t) = line.strip_prefix("#EXT-X-TARGETDURATION:") {
            out.target = t.trim().parse().ok().filter(|t: &f32| t.is_finite()).unwrap_or(2.0);
        } else if let Some(tags) = line.strip_prefix("#EXT-X-MAP:") {
            map = attribute(tags, "URI").map(|u| resolve(base, u));
        } else if let Some(rest) = line.strip_prefix("#EXTINF:") {
            let (seconds, name) = rest.split_once(',').unwrap_or((rest, ""));
            duration = seconds.trim().parse().ok().filter(|s: &f32| s.is_finite() && *s >= 0.0);
            title = name.trim().to_string();
        } else if line == "#EXT-X-DISCONTINUITY" {
            discontinuity = true;
        } else if let Some(tags) = line.strip_prefix("#EXT-X-DATERANGE:") {
            // An ad break Twitch stitched in: what follows, until the stream's own segments come back, is the ad's.
            if attribute(tags, "CLASS") == Some("twitch-stitched-ad") || attribute(tags, "ID").is_some_and(|id| id.starts_with("stitched-ad-")) {
                ad_break = true;
            }
        } else if let Some(when) = line.strip_prefix("#EXT-X-PROGRAM-DATE-TIME:") {
            date = seconds_since_1970(when.trim());
        } else if line == "#EXT-X-ENDLIST" {
            out.ended = true;
        } else if !line.is_empty() && !line.starts_with('#') {
            // "live" is the stream's own, and ends an ad break; another title is an ad's; none says nothing new.
            let ad = match title.as_str() {
                "live" => {
                    ad_break = false;
                    false
                }
                "" => ad_break,
                _ => true,
            };
            let seconds = duration.take().unwrap_or(out.target);
            out.segments.push(Segment { sequence, duration: seconds, url: resolve(base, line), map: map.clone(), discontinuity, ad, date });
            // One with no date of its own follows on from the one before.
            (sequence, discontinuity, date) = (sequence + 1, false, date.map(|d| d + f64::from(seconds)));
        }
    }
    Some(out)
}

/// An ISO 8601 date and time (`2024-01-13T16:03:47.085Z`, or with `+01:00` for the Z), in seconds since 1970.
fn seconds_since_1970(when: &str) -> Option<f64> {
    let (day, time) = when.split_once('T')?;
    let mut ymd = day.split('-').map(|n| n.parse::<i64>().ok());
    let (y, m, d) = (ymd.next()??, ymd.next()??, ymd.next()??);
    // Where the clock's time ends and its offset from UTC begins.
    let (clock, offset) = match time.find(['Z', '+', '-']) {
        Some(i) => (&time[..i], &time[i..]),
        None => (time, "Z"),
    };
    let mut hms = clock.split(':').map(|n| n.parse::<f64>().ok());
    let seconds = hms.next()?? * 3600.0 + hms.next()?? * 60.0 + hms.next().flatten().unwrap_or(0.0);
    let ahead = match offset.strip_prefix(['+', '-']) {
        Some(by) => {
            let (h, min) = by.split_once(':').unwrap_or((by, "0"));
            (h.parse::<f64>().ok()? * 3600.0 + min.parse::<f64>().ok()? * 60.0) * if offset.starts_with('-') { -1.0 } else { 1.0 }
        }
        None => 0.0,
    };
    // Days since 1970-01-01, by the usual count from March (Howard Hinnant's days_from_civil).
    let y = if m <= 2 { y - 1 } else { y };
    let era = y.div_euclid(400);
    let yoe = y - era * 400;
    let doy = (153 * (m + if m > 2 { -3 } else { 9 }) + 2) / 5 + d - 1;
    let days = era * 146_097 + yoe * 365 + yoe / 4 - yoe / 100 + doy - 719_468;
    Some(days as f64 * 86_400.0 + seconds - ahead)
}

/// The value of `key` in an attribute list (`A=1,B="x,y"`), without its quotes.
fn attribute<'a>(tags: &'a str, key: &str) -> Option<&'a str> {
    let mut rest = tags;
    while !rest.is_empty() {
        let (name, after) = rest.split_once('=')?;
        let (value, next) = match after.strip_prefix('"') {
            Some(quoted) => {
                let end = quoted.find('"')?;
                (&quoted[..end], quoted[end + 1..].strip_prefix(',').unwrap_or(&quoted[end + 1..]))
            }
            None => after.split_once(',').unwrap_or((after, "")),
        };
        if name.trim() == key {
            return Some(value);
        }
        rest = next;
    }
    None
}

/// `url`, made whole against `base` if it's relative.
fn resolve(base: &str, url: &str) -> String {
    if url.contains("://") {
        return url.to_string();
    }
    let origin_end = base.find("://").map_or(0, |i| i + 3);
    if let Some(path) = url.strip_prefix('/') {
        let host_end = base[origin_end..].find('/').map_or(base.len(), |i| origin_end + i);
        return format!("{}/{path}", &base[..host_end]);
    }
    let dir = base.split('?').next().unwrap_or(base);
    let dir = &dir[..dir.rfind('/').filter(|i| *i >= origin_end).map_or(dir.len(), |i| i + 1)];
    format!("{dir}{url}")
}

#[cfg(test)]
mod tests {
    use super::*;

    const MASTER: &str = "#EXTM3U\n\
        #EXT-X-SESSION-DATA:DATA-ID=\"NODE\",VALUE=\"x\"\n\
        #EXT-X-STREAM-INF:BANDWIDTH=8042999,RESOLUTION=1920x1080,CODECS=\"avc1.4D402A,mp4a.40.2\",FRAME-RATE=60.000,STABLE-VARIANT-ID=\"1080p60\",IVS-NAME=\"1080p60\"\n\
        https://host.example/v1/playlist/aaa.m3u8\n\
        #EXT-X-STREAM-INF:BANDWIDTH=216299,RESOLUTION=284x160,CODECS=\"avc1.4D400C,mp4a.40.2\",FRAME-RATE=30.000,IVS-NAME=\"160p30\"\n\
        https://host.example/v1/playlist/bbb.m3u8\n\
        #EXT-X-STREAM-INF:BANDWIDTH=1327200,RESOLUTION=852x480,CODECS=\"avc1.4D401F,mp4a.40.2\",FRAME-RATE=30.000,IVS-NAME=\"480p30\"\n\
        480p.m3u8\n\
        #EXT-X-STREAM-INF:BANDWIDTH=160000,CODECS=\"mp4a.40.2\",IVS-NAME=\"audio_only\"\n\
        https://host.example/v1/playlist/ccc.m3u8\n";

    #[test]
    fn renditions_come_lowest_first_with_a_picture_and_whole_addresses() {
        let v = variants(MASTER, "https://usher.example/api/channel/hls/x.m3u8?token=1");
        assert_eq!(v.iter().map(|v| (v.bandwidth, v.width, v.height)).collect::<Vec<_>>(), [(216299, 284, 160), (1327200, 852, 480), (8042999, 1920, 1080)], "the audio-only one left out");
        assert_eq!(v[1].url, "https://usher.example/api/channel/hls/480p.m3u8", "relative to the master's folder, not its query");
        assert_eq!(v[0].url, "https://host.example/v1/playlist/bbb.m3u8");
        assert_eq!(v[0].codecs, "avc1.4D400C,mp4a.40.2");
        assert_eq!(v.iter().map(|v| v.frames_a_second).collect::<Vec<_>>(), [30.0, 30.0, 60.0]);
    }

    const TS: &str = "#EXTM3U\n#EXT-X-VERSION:3\n#EXT-X-TARGETDURATION:6\n#EXT-X-MEDIA-SEQUENCE:16610\n\
        #EXT-X-TWITCH-LIVE-SEQUENCE:16610\n\
        #EXT-X-DATERANGE:ID=\"playlist-creation-1\",CLASS=\"timestamp\",START-DATE=\"2024-01-13T16:03:36.945Z\",END-ON-NEXT=YES\n\
        #EXT-X-PROGRAM-DATE-TIME:2024-01-13T16:03:04.231Z\n#EXTINF:2.000,live\nhttps://host.example/v1/segment/s1.ts\n\
        #EXT-X-PROGRAM-DATE-TIME:2024-01-13T16:03:06.231Z\n#EXTINF:2.000,live\nhttps://host.example/v1/segment/s2.ts\n\
        #EXT-X-DATERANGE:ID=\"stitched-ad-1\",CLASS=\"twitch-stitched-ad\",START-DATE=\"2024-01-13T16:03:08.231Z\",DURATION=30\n\
        #EXT-X-DISCONTINUITY\n#EXTINF:2.002,Amazon|123\nhttps://host.example/v1/segment/ad1.ts\n\
        #EXTINF:2.002,\nhttps://host.example/v1/segment/ad2.ts\n\
        #EXT-X-DISCONTINUITY\n#EXTINF:2.000,live\nhttps://host.example/v1/segment/s3.ts\n";

    #[test]
    fn a_ts_playlist_numbers_its_segments_and_marks_the_ad_break() {
        let m = media(TS, "https://host.example/v1/playlist/x.m3u8").unwrap();
        assert_eq!(m.target, 6.0);
        assert!(!m.ended);
        let seen: Vec<_> = m.segments.iter().map(|s| (s.sequence, s.discontinuity, s.ad, s.map.is_some())).collect();
        assert_eq!(seen, [(16610, false, false, false), (16611, false, false, false), (16612, true, true, false), (16613, false, true, false), (16614, true, false, false)]);
        assert_eq!(m.segments[2].duration, 2.002);
        assert_eq!(m.segments[4].url, "https://host.example/v1/segment/s3.ts");
        // The first segment's date, 2024-01-13T16:03:04.231Z; the ad's segments have no date of their own here, and follow on.
        let dates: Vec<_> = m.segments.iter().map(|s| ((s.date.unwrap() - 1_705_161_784.0) * 1000.0).round() as i64).collect();
        assert_eq!(dates, [231, 2231, 4231, 6233, 8235]);
    }

    /// A stream that starts with an ad, as Twitch sends one: nothing but the ad's segments, from 0, its DATERANGE
    /// before them with the attributes in any order, and others that aren't ads'.
    const PREROLL: &str = "#EXTM3U\n#EXT-X-VERSION:3\n#EXT-X-TARGETDURATION:5\n#EXT-X-MEDIA-SEQUENCE:0\n#EXT-X-START:TIME-OFFSET=0.000\n\
        #EXT-X-DATERANGE:ID=\"playlist-session-1761228882\",CLASS=\"twitch-session\",START-DATE=\"2025-10-23T14:14:42.893Z\",END-ON-NEXT=YES\n\
        #EXT-X-DATERANGE:ID=\"stitched-ad-1761228876-15049949993\",START-DATE=\"2025-10-23T14:14:36.102Z\",DURATION=15.050,X-TV-TWITCH-AD-URL=\"https://help.twitch.tv/\",X-TV-TWITCH-AD-ROLL-TYPE=\"PREROLL\",CLASS=\"twitch-stitched-ad\"\n\
        #EXT-X-DATERANGE:ID=\"source-1761228876\",CLASS=\"twitch-stream-source\",START-DATE=\"2025-10-23T14:14:36.102Z\",END-ON-NEXT=YES,X-TV-TWITCH-STREAM-SOURCE=\"Amazon|2474283100401\"\n\
        #EXT-X-DATERANGE:ID=\"maf-ad-1780476352-60000000000\",CLASS=\"twitch-maf-ad\",START-DATE=\"2026-06-03T08:45:52.497Z\",PLANNED-DURATION=60.000\n\
        #EXT-X-DISCONTINUITY\n#EXT-X-PROGRAM-DATE-TIME:2025-10-23T14:14:36.102Z\n#EXTINF:2.002,Amazon|2474283100401\nhttps://host.example/v1/segment/ad0.ts\n\
        #EXT-X-PROGRAM-DATE-TIME:2025-10-23T14:14:38.104Z\n#EXTINF:0.168,Amazon|2474283100401\nhttps://host.example/v1/segment/ad1.ts\n\
        #EXT-X-DATERANGE:ID=\"source-1761228891\",CLASS=\"twitch-stream-source\",START-DATE=\"2025-10-23T14:14:38.272Z\",END-ON-NEXT=YES,X-TV-TWITCH-STREAM-SOURCE=\"live\"\n\
        #EXT-X-DISCONTINUITY\n#EXT-X-TWITCH-LIVE-SEQUENCE:7623\n#EXT-X-TWITCH-PREFETCH:https://host.example/v1/segment/soon.ts\n";

    #[test]
    fn a_stream_that_starts_with_an_ad_is_all_ad_from_nought() {
        let m = media(PREROLL, "https://host.example/v1/playlist/x.m3u8").unwrap();
        let seen: Vec<_> = m.segments.iter().map(|s| (s.sequence, s.discontinuity, s.ad, s.duration)).collect();
        assert_eq!(seen, [(0, true, true, 2.002), (1, false, true, 0.168)], "and what's only on its way (prefetch) isn't a segment yet");
        // The one cue that isn't a stitched ad's (an ad Twitch's own player would fetch by itself) makes nothing an ad.
        let cue = "#EXTM3U\n#EXT-X-DATERANGE:ID=\"maf-ad-1\",CLASS=\"twitch-maf-ad\",START-DATE=\"2026-06-03T08:45:52.497Z\"\n#EXTINF:2.000,live\na.ts\n#EXTINF:2.000,\nb.ts\n";
        assert!(media(cue, "https://host.example/x.m3u8").unwrap().segments.iter().all(|s| !s.ad));
    }

    #[test]
    fn dates_are_read_whatever_their_offset() {
        assert_eq!(seconds_since_1970("1970-01-01T00:00:00Z"), Some(0.0));
        assert_eq!(seconds_since_1970("2024-01-13T16:03:47.085Z").map(|s| (s * 1000.0).round() as i64), Some(1_705_161_827_085));
        assert_eq!(seconds_since_1970("2024-01-13T08:04:16.023-08:00").map(|s| (s * 1000.0).round() as i64), Some(1_705_161_856_023));
        assert_eq!(seconds_since_1970("2024-02-29T23:59:59+01:00"), Some(1_709_247_599.0));
        assert_eq!(seconds_since_1970("yesterday"), None);
    }

    const MP4: &str = "#EXTM3U\n#EXT-X-VERSION:6\n#EXT-X-TARGETDURATION:6\n#EXT-X-MEDIA-SEQUENCE:6705\n\
        #EXT-X-MAP:URI=\"https://host.example/v1/map/init160.mp4\"\n\
        #EXTINF:2.000,live\nhttps://host.example/v1/segment/a.mp4\n#EXTINF:2.000,live\nhttps://host.example/v1/segment/b.mp4\n\
        #EXT-X-DISCONTINUITY\n#EXT-X-MAP:URI=\"other-init.mp4\"\n#EXTINF:2.000,live\nhttps://host.example/v1/segment/c.mp4\n#EXT-X-ENDLIST\n";

    #[test]
    fn an_mp4_playlist_says_which_init_each_segment_needs_and_when_its_over() {
        let m = media(MP4, "https://host.example/v1/playlist/x.m3u8").unwrap();
        let maps: Vec<_> = m.segments.iter().map(|s| s.map.clone().unwrap()).collect();
        assert_eq!(maps, ["https://host.example/v1/map/init160.mp4", "https://host.example/v1/map/init160.mp4", "https://host.example/v1/playlist/other-init.mp4"]);
        assert_eq!(m.segments.iter().map(|s| s.sequence).collect::<Vec<_>>(), [6705, 6706, 6707]);
        assert!(m.ended);
    }

    #[test]
    fn what_isnt_a_playlist_is_nothing() {
        assert_eq!(media("<html>Not Found</html>", "https://x/"), None);
        assert_eq!(variants("", "https://x/"), []);
    }

    #[test]
    fn attributes_are_read_with_their_commas_and_quotes() {
        let tags = "BANDWIDTH=1,CODECS=\"avc1.4D401F,mp4a.40.2\",RESOLUTION=852x480";
        assert_eq!(attribute(tags, "CODECS"), Some("avc1.4D401F,mp4a.40.2"));
        assert_eq!(attribute(tags, "RESOLUTION"), Some("852x480"));
        assert_eq!(attribute(tags, "FRAME-RATE"), None);
        assert_eq!(resolve("https://a.example/x/y.m3u8", "/z.ts"), "https://a.example/z.ts");
        assert_eq!(resolve("https://a.example/x/y.m3u8", "z.ts"), "https://a.example/x/z.ts");
    }
}

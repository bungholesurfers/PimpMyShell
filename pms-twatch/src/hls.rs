//! Twitch's HLS playlists, read: the master playlist's renditions, and a rendition's media playlist, its segments one after
//! another with their numbers. Twitch gives every rendition of a stream the same numbers and times, so going from one to
//! another at a segment is seamless.
//!
//! Twitch sends two kinds: segments of MPEG-TS (version 3), or fragmented MP4 (version 6, with an init segment named by
//! `EXT-X-MAP` that each rendition has its own of). An ad break's segments aren't titled "live", and one may follow
//! `EXT-X-DISCONTINUITY`: its times aren't the stream's.

/// A rendition of the stream, with a picture: audio-only ones are left out.
#[derive(Clone, Debug, PartialEq)]
pub struct Variant {
    /// Bits a second, as the master playlist says: what the daemon's told and tells, `rate` and `cap`.
    pub bandwidth: u32,
    pub height: u32,
    /// Its formats, as an RFC 6381 list: what MSE is told it'll be given.
    pub codecs: String,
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
        let height = attribute(tags, "RESOLUTION").and_then(|r| r.split_once('x')).and_then(|(_, h)| h.parse().ok());
        if let (Some(bandwidth), Some(height)) = (bandwidth, height) {
            let codecs = attribute(tags, "CODECS").unwrap_or("avc1.4D401F,mp4a.40.2").to_string();
            out.push(Variant { bandwidth, height, codecs, url: resolve(base, url) });
        }
    }
    out.sort_by_key(|v| v.bandwidth);
    out
}

/// A rendition's media playlist, as it is now.
#[derive(Clone, Debug, PartialEq, Default)]
pub struct Media {
    /// The longest a segment may be, in seconds: how often it's worth looking again.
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
}

/// What `text` says, its addresses made whole against `base`. None if it isn't a media playlist.
pub fn media(text: &str, base: &str) -> Option<Media> {
    if !text.trim_start().starts_with("#EXTM3U") {
        return None;
    }
    let mut out = Media { target: 2.0, ..Media::default() };
    let (mut sequence, mut map, mut duration, mut title, mut discontinuity, mut ad_break) = (0u64, None, None::<f32>, String::new(), false, false);
    for line in text.lines().map(str::trim) {
        if let Some(n) = line.strip_prefix("#EXT-X-MEDIA-SEQUENCE:") {
            sequence = n.trim().parse().unwrap_or(0);
        } else if let Some(t) = line.strip_prefix("#EXT-X-TARGETDURATION:") {
            out.target = t.trim().parse().unwrap_or(2.0);
        } else if let Some(tags) = line.strip_prefix("#EXT-X-MAP:") {
            map = attribute(tags, "URI").map(|u| resolve(base, u));
        } else if let Some(rest) = line.strip_prefix("#EXTINF:") {
            let (seconds, name) = rest.split_once(',').unwrap_or((rest, ""));
            duration = seconds.trim().parse().ok();
            title = name.trim().to_string();
        } else if line == "#EXT-X-DISCONTINUITY" {
            discontinuity = true;
        } else if let Some(tags) = line.strip_prefix("#EXT-X-DATERANGE:") {
            // An ad break Twitch stitched in: what follows, until the stream's own segments come back, is the ad's.
            if attribute(tags, "CLASS") == Some("twitch-stitched-ad") {
                ad_break = true;
            }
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
            out.segments.push(Segment { sequence, duration: duration.take().unwrap_or(out.target), url: resolve(base, line), map: map.clone(), discontinuity, ad });
            (sequence, discontinuity) = (sequence + 1, false);
        }
    }
    Some(out)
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
        assert_eq!(v.iter().map(|v| (v.bandwidth, v.height)).collect::<Vec<_>>(), [(216299, 160), (1327200, 480), (8042999, 1080)], "the audio-only one left out");
        assert_eq!(v[1].url, "https://usher.example/api/channel/hls/480p.m3u8", "relative to the master's folder, not its query");
        assert_eq!(v[0].url, "https://host.example/v1/playlist/bbb.m3u8");
        assert_eq!(v[0].codecs, "avc1.4D400C,mp4a.40.2");
    }

    const TS: &str = "#EXTM3U\n#EXT-X-VERSION:3\n#EXT-X-TARGETDURATION:6\n#EXT-X-MEDIA-SEQUENCE:16610\n\
        #EXT-X-TWITCH-LIVE-SEQUENCE:16610\n\
        #EXT-X-DATERANGE:ID=\"playlist-creation-1\",CLASS=\"timestamp\",START-DATE=\"2026-11-26T09:05:36.945Z\",END-ON-NEXT=YES\n\
        #EXT-X-PROGRAM-DATE-TIME:2026-11-26T09:05:04.231Z\n#EXTINF:2.000,live\nhttps://host.example/v1/segment/s1.ts\n\
        #EXT-X-PROGRAM-DATE-TIME:2026-11-26T09:05:06.231Z\n#EXTINF:2.000,live\nhttps://host.example/v1/segment/s2.ts\n\
        #EXT-X-DATERANGE:ID=\"stitched-ad-1\",CLASS=\"twitch-stitched-ad\",START-DATE=\"2026-11-26T09:05:08.231Z\",DURATION=30\n\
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

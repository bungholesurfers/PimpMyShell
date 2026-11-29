//! The favorites' own pictures, for the list on the Twatch TV page: each one's file as the daemon keeps it (pms's twatch/faces.rs
//! fetches them, and makes each file itself from plain pixels; `pms_tap::face_file` says where they are). Nothing here goes
//! online. A file's bytes are read once and kept, and its file's looked at again only every couple of seconds, for a picture
//! that's come, gone or changed since.

use std::collections::HashMap;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant, SystemTime};

/// How big a picture is in the list, each way, in DIPs.
pub const SIZE: f32 = 24.0;
/// How often a favorite's file is looked at again.
const LOOK_EVERY: Duration = Duration::from_secs(2);
/// The most a picture's file can be and still be one of the daemon's, which are 70 pixels each way and a few KB.
const MOST: u64 = 256 * 1024;

/// A favorite's picture: its file's bytes, a PNG, and its file's size and time, which tell it from the one before it.
#[derive(Clone)]
pub struct Face {
    pub png: Arc<[u8]>,
    pub stamp: (u64, Option<SystemTime>),
}

/// What's known of each favorite's picture, by handle: when its file was last looked at, and the picture, if there was one.
type Kept = HashMap<String, (Instant, Option<Face>)>;
static KEPT: Mutex<Option<Kept>> = Mutex::new(None);

/// Favorite `handle`'s picture, if it has one. The same bytes each time (the very same, not a copy: WinUI knows a picture it's
/// already showing by that), until the file's another.
pub fn face(handle: &str) -> Option<Face> {
    let mut kept = KEPT.lock().ok()?;
    let kept = kept.get_or_insert_with(HashMap::new);
    if let Some((_, face)) = kept.get(handle).filter(|(looked, _)| looked.elapsed() < LOOK_EVERY) {
        return face.clone();
    }
    let was = kept.remove(handle).and_then(|(_, face)| face);
    let face = read(handle, was);
    kept.insert(handle.to_string(), (Instant::now(), face.clone()));
    face
}

/// The picture in `handle`'s file now: `was`, if the file's the one that was read then.
fn read(handle: &str, was: Option<Face>) -> Option<Face> {
    let file = pms_tap::face_file(handle)?;
    let meta = std::fs::metadata(&file).ok().filter(|m| m.is_file() && m.len() <= MOST)?;
    let stamp = (meta.len(), meta.modified().ok());
    match was.filter(|was| was.stamp == stamp) {
        Some(was) => Some(was),
        None => Some(Face { png: std::fs::read(&file).ok()?.into(), stamp }),
    }
}

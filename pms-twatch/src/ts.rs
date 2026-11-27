//! MPEG-TS, as far as it takes to leave a stream's sound out of it before Windows' Media Engine is given it (engine.rs): a
//! muted set that's given the sound decodes it all the same and keeps a stream of silence open to Windows' mixer, which came
//! to a third of what the set cost the CPU (pms-notes, media-engine-spike-2026-11-26). Asking the engine itself to leave the
//! track out stops a live stream dead, so it's taken out here, where the stream's ours.
//!
//! A TS stream is packets of 188 bytes, each of one stream (its PID). The table of programmes (PAT, PID 0) says where the
//! programme's map is (PMT), and the map says which PID is what: the map goes on without the sound's entries, with its
//! checksum made again, and the sound's packets aren't passed on.

const PACKET: usize = 188;
/// The stream types that are sound: MPEG audio (two of them), AAC as ADTS and as LATM, AC-3 and E-AC-3.
const SOUND: [u8; 6] = [0x03, 0x04, 0x0F, 0x11, 0x81, 0x87];

/// What's known of a stream so far: where its map is, and which PIDs are its sound.
#[derive(Default)]
pub struct Sound {
    map: Option<u16>,
    pids: Vec<u16>,
}

impl Sound {
    /// `data`, whole packets as each segment is, without the sound. None if this isn't a stream it can be taken out of (what
    /// isn't packets, a map over more than one packet, the stream's clock kept on the sound's PID): then it's passed on whole.
    pub fn without(&mut self, data: &[u8]) -> Option<Vec<u8>> {
        if data.is_empty() || !data.len().is_multiple_of(PACKET) {
            return None;
        }
        let mut out = Vec::with_capacity(data.len());
        for packet in data.as_chunks::<PACKET>().0 {
            if packet[0] != 0x47 {
                return None;
            }
            let pid = u16::from(packet[1] & 0x1F) << 8 | u16::from(packet[2]);
            let starts = packet[1] & 0x40 != 0;
            // After the header, the adaptation field if there's one, then what it carries.
            let payload = match (packet[3] >> 4) & 3 {
                1 => Some(4),
                3 => Some(5 + usize::from(packet[4])).filter(|at| *at < PACKET),
                _ => None,
            };
            if pid == 0 && starts {
                if let Some(section) = payload.and_then(|at| section(packet, at)) {
                    // Each programme's number and its map's PID; number 0 is something else (the network's table).
                    self.map = section.get(8..section.len().saturating_sub(4))?.as_chunks::<4>().0.iter().find(|e| e[0] != 0 || e[1] != 0).map(|e| u16::from(e[2] & 0x1F) << 8 | u16::from(e[3]));
                }
            } else if Some(pid) == self.map && starts {
                let at = payload?;
                let (start, section) = (at + 1 + usize::from(packet[at]), section(packet, at)?);
                let (map, pids) = quiet(section)?;
                self.pids = pids;
                out.extend_from_slice(&packet[..start]);
                out.extend_from_slice(&map);
                out.resize(out.len() + PACKET - start - map.len(), 0xFF);
                continue;
            } else if self.pids.contains(&pid) {
                continue;
            }
            out.extend_from_slice(packet);
        }
        Some(out)
    }
}

/// The table that starts in `packet`'s payload (at `at`: a byte that says how far on it starts, then it), all of it: None
/// if it goes on into another packet.
fn section(packet: &[u8], at: usize) -> Option<&[u8]> {
    let start = at + 1 + usize::from(*packet.get(at)?);
    let length = 3 + (usize::from(packet.get(start + 1)? & 0x0F) << 8 | usize::from(*packet.get(start + 2)?));
    packet.get(start..start + length).filter(|s| s.len() >= 12)
}

/// A programme's map without its sound, and the PIDs the sound was on. None if it isn't a map, or the clock's on one of them.
fn quiet(map: &[u8]) -> Option<(Vec<u8>, Vec<u16>)> {
    if map[0] != 0x02 {
        return None;
    }
    let clock = u16::from(map[8] & 0x1F) << 8 | u16::from(map[9]);
    let streams = 12 + (usize::from(map[10] & 0x0F) << 8 | usize::from(map[11]));
    let end = map.len() - 4;
    let (mut out, mut pids, mut at) = (map.get(..streams)?.to_vec(), Vec::new(), streams);
    while at + 5 <= end {
        let pid = u16::from(map[at + 1] & 0x1F) << 8 | u16::from(map[at + 2]);
        let next = at + 5 + (usize::from(map[at + 3] & 0x0F) << 8 | usize::from(map[at + 4]));
        let entry = map.get(at..next).filter(|_| next <= end)?;
        if SOUND.contains(&map[at]) {
            if pid == clock {
                return None;
            }
            pids.push(pid);
        } else {
            out.extend_from_slice(entry);
        }
        at = next;
    }
    // How long it is now, from after the length itself, with its checksum.
    let length = out.len() - 3 + 4;
    out[1] = (out[1] & 0xF0) | (length >> 8) as u8;
    out[2] = length as u8;
    let sum = checksum(&out);
    out.extend_from_slice(&sum.to_be_bytes());
    Some((out, pids))
}

/// MPEG-2's CRC-32: over a whole table, its own checksum included, it comes to 0.
fn checksum(data: &[u8]) -> u32 {
    let mut sum = 0xFFFF_FFFFu32;
    for byte in data {
        sum ^= u32::from(*byte) << 24;
        for _ in 0..8 {
            sum = if sum & 0x8000_0000 != 0 { (sum << 1) ^ 0x04C1_1DB7 } else { sum << 1 };
        }
    }
    sum
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The start of a segment of Twitch's, 2026-11-26: its table of programmes, and its map, which has AAC on PID 0x100, H.264
    /// on 0x101 (with the clock) and timed metadata on 0x102.
    const PAT: &str = "4740001c0000b00d0001c100000001f0002ab104b2";
    const PMT: &str = "4750001c0002b03c0001c10000e101f011250fffff49443320ff49443320001f00010fe100f0001be101f00015e102f00f260dffff49443320ff49443320000fc14fa2ed";

    fn packet(hex: &str) -> Vec<u8> {
        let mut p: Vec<u8> = (0..hex.len() / 2).map(|i| u8::from_str_radix(&hex[2 * i..2 * i + 2], 16).unwrap()).collect();
        p.resize(PACKET, 0xFF);
        p
    }

    /// A packet of `pid`'s, with nothing much in it.
    fn of(pid: u16) -> Vec<u8> {
        let mut p = vec![0x47, (pid >> 8) as u8, pid as u8, 0x10];
        p.resize(PACKET, pid as u8);
        p
    }

    fn pid(packet: &[u8]) -> u16 {
        u16::from(packet[1] & 0x1F) << 8 | u16::from(packet[2])
    }

    #[test]
    fn the_sound_goes_and_the_map_no_longer_lists_it() {
        let stream: Vec<u8> = [packet(PAT), packet(PMT), of(0x102), of(0x101), of(0x100), of(0x101), of(0x100), of(0x100), of(0x101)].concat();
        let mut sound = Sound::default();
        let out = sound.without(&stream).unwrap();
        let packets: Vec<&[u8]> = out.chunks(PACKET).collect();
        assert_eq!(packets.iter().map(|p| pid(p)).collect::<Vec<_>>(), [0, 0x1000, 0x102, 0x101, 0x101, 0x101], "whole packets, the sound's gone");
        assert_eq!(packets[0], packet(PAT), "the rest as it was");
        // The map: as long as it says, its checksum right, the picture and the metadata in it, and no AAC.
        let map = section(packets[1], 4).unwrap();
        assert_eq!(map.len(), 0x3C + 3 - 5, "one entry of 5 bytes shorter");
        assert_eq!(checksum(map), 0, "its checksum's its own");
        assert_eq!(checksum(section(&packet(PMT), 4).unwrap()), 0, "as Twitch's was");
        let (again, pids) = quiet(map).unwrap();
        assert_eq!((again.as_slice(), pids), (map, vec![]), "nothing left to take out");
        assert!(packets[1][4 + 1 + map.len()..].iter().all(|b| *b == 0xFF), "and the packet's filled out");
        // The next segment starts with its tables again; and sound that comes before them is known for what it is.
        let next: Vec<u8> = [of(0x100), packet(PAT), packet(PMT), of(0x101)].concat();
        assert_eq!(sound.without(&next).unwrap().chunks(PACKET).map(pid).collect::<Vec<_>>(), [0, 0x1000, 0x101]);
    }

    #[test]
    fn what_it_cant_take_the_sound_out_of_is_left_alone() {
        let mut sound = Sound::default();
        assert_eq!(sound.without(&[0x47; 100]), None, "not whole packets");
        assert_eq!(sound.without(&[0u8; PACKET]), None, "not packets at all");
        // The clock on the sound's PID: taking that out would leave the picture nothing to go by.
        let clocked = PMT.replace("c10000e101f011", "c10000e100f011");
        assert_eq!(Sound::default().without(&[packet(PAT), packet(&clocked)].concat()), None);
        // A stream with no sound comes through as it is.
        let silent: Vec<u8> = [packet(PAT), of(0x101)].concat();
        assert_eq!(Sound::default().without(&silent).unwrap(), silent);
    }
}

//! The album a music arm's release is made of: each track of one MusicBrainz release as a
//! FLAC file of silence as long as the track, tagged with the release's and the track's
//! MusicBrainz ids, so a curator matching what it downloaded against MusicBrainz knows it.

use super::news::Posted;

/// One track: its title, its MusicBrainz recording and release-track ids, and its length
/// in milliseconds.
#[derive(Debug)]
pub struct Track {
    title: &'static str,
    recording: &'static str,
    release_track: &'static str,
    milliseconds: u64,
}

/// One MusicBrainz release, and its tracks in order.
#[derive(Debug)]
pub struct Album {
    /// The artist, as MusicBrainz credits it.
    artist: &'static str,
    /// The title.
    title: &'static str,
    /// The year it came out.
    year: &'static str,
    /// The MusicBrainz release id.
    release: &'static str,
    /// The MusicBrainz release group id.
    group: &'static str,
    /// The MusicBrainz artist id.
    artist_id: &'static str,
    /// Its tracks.
    tracks: &'static [Track],
}

/// Nine Inch Nails' The Slip, as its 2008-06-12 digital release lists it.
pub const THE_SLIP: Album = Album {
    artist: "Nine Inch Nails",
    title: "The Slip",
    year: "2008",
    release: "34b48e96-b1fa-4f5f-a95b-95d668bd956c",
    group: "5990b23f-6412-3eaf-989c-a4831f4f95f7",
    artist_id: "b7ffd2af-418f-4be2-bdd1-22f8b48613da",
    tracks: &[
        Track {
            title: "999,999",
            recording: "30f3f33e-8d0c-4e69-8539-cbd701d18f28",
            release_track: "e08f1dac-2fc3-4384-ae1b-c988d808a655",
            milliseconds: 85_159,
        },
        Track {
            title: "1,000,000",
            recording: "99244237-850b-4a93-904d-57305bcadb4e",
            release_track: "77fb178a-1496-4566-9325-ea5d278bbde9",
            milliseconds: 236_197,
        },
        Track {
            title: "Letting You",
            recording: "b4a88e68-f66e-4155-8ef4-9f9f46944767",
            release_track: "9e994cff-68f5-44e6-bb21-dd1e223bb779",
            milliseconds: 229_510,
        },
        Track {
            title: "Discipline",
            recording: "a58a2b13-70b5-44c2-9fd5-67f93db17de7",
            release_track: "62bc9d58-9b42-49da-954f-09f9ddd6fb5f",
            milliseconds: 259_183,
        },
        Track {
            title: "Echoplex",
            recording: "52646e3f-1fc0-4a1d-a089-08ac33a30973",
            release_track: "a61feac9-c407-4b1e-8611-0c73f8768497",
            milliseconds: 285_238,
        },
        Track {
            title: "Head Down",
            recording: "b4f9917f-4514-4e3e-aea3-3f901a9c69a7",
            release_track: "bdee816b-8f83-42df-beae-131a80bccc4a",
            milliseconds: 295_459,
        },
        Track {
            title: "Lights in the Sky",
            recording: "d7d5eb38-bb10-4cd8-9542-f489e9f16e73",
            release_track: "aa466363-96bf-46ec-9a7c-48a41d98a863",
            milliseconds: 209_637,
        },
        Track {
            title: "Corona Radiata",
            recording: "3c55ef28-626b-4cb2-81a6-acc37b189a3f",
            release_track: "3a282d9f-9ece-4fb4-a610-156ab441e1e0",
            milliseconds: 453_698,
        },
        Track {
            title: "The Four of Us Are Dying",
            recording: "d7cbbdd6-96da-4da5-b01f-53eb72e73d16",
            release_track: "2f584195-0d68-4b01-8ea6-695043335434",
            milliseconds: 277_628,
        },
        Track {
            title: "Demon Seed",
            recording: "9f06df64-a373-492e-9a23-6a14a3fde97e",
            release_track: "ab101f9b-87fd-4ba2-960a-944546d7e0e5",
            milliseconds: 299_408,
        },
    ],
};

/// The samples each channel holds per second.
const RATE: u64 = 44_100;

/// The samples of each channel one frame holds, but the last.
const BLOCK: u64 = 4_096;

/// What opens every FLAC file.
const MARKER: &[u8] = b"fLaC";

/// The type of the block describing the stream.
const STREAMINFO: u8 = 0;

/// The type of the block holding the tags.
const VORBIS_COMMENT: u8 = 4;

/// The flag a metadata block's header sets on the last block.
const LAST: u8 = 0x80;

/// The two bytes every frame opens with: the sync code, a fixed block size.
const SYNC: [u8; 2] = [0xFF, 0xF8];

/// A frame's block size code for [`BLOCK`] samples.
const FULL_BLOCK: u8 = 0b1100;

/// A frame's block size code naming its size, less one, in 16 bits after the header.
const SIZED_BLOCK: u8 = 0b0111;

/// A frame's sample rate code for 44.1 kHz.
const AT_RATE: u8 = 0b1001;

/// A frame's channel assignment (left and right, independent) and sample size (16 bits).
const CHANNELS_AND_DEPTH: u8 = 0b0001_1000;

/// One channel's subframe of silence: a constant subframe holding the sample 0.
const SILENT: [u8; 3] = [0, 0, 0];

/// The polynomial of a frame header's CRC-8.
const CRC8: u8 = 0x07;

/// The polynomial of a frame's CRC-16.
const CRC16: u16 = 0x8005;

/// What the tags name as having written the file.
const VENDOR: &str = "lemonfiber arm";

impl Album {
    /// Each track as the file the release holds it in.
    #[must_use]
    pub fn files(&self) -> Vec<Posted> {
        self.tracks
            .iter()
            .enumerate()
            .map(|(at, track)| Posted {
                name: format!("{:02} - {}.flac", at + 1, track.title),
                bytes: self.flac(at + 1, track),
            })
            .collect()
    }

    /// `track`, the `number`th, as a FLAC file of silence as long as it, tagged.
    fn flac(&self, number: usize, track: &Track) -> Vec<u8> {
        let samples = track.milliseconds * RATE / 1_000;
        let tags = [
            ("ARTIST", self.artist.to_owned()),
            ("ALBUMARTIST", self.artist.to_owned()),
            ("ALBUM", self.title.to_owned()),
            ("TITLE", track.title.to_owned()),
            ("DATE", self.year.to_owned()),
            ("TRACKNUMBER", number.to_string()),
            ("TRACKTOTAL", self.tracks.len().to_string()),
            ("MUSICBRAINZ_ALBUMID", self.release.to_owned()),
            ("MUSICBRAINZ_RELEASEGROUPID", self.group.to_owned()),
            ("MUSICBRAINZ_ARTISTID", self.artist_id.to_owned()),
            ("MUSICBRAINZ_ALBUMARTISTID", self.artist_id.to_owned()),
            ("MUSICBRAINZ_TRACKID", track.recording.to_owned()),
            ("MUSICBRAINZ_RELEASETRACKID", track.release_track.to_owned()),
        ];
        let mut file = MARKER.to_vec();
        file.extend(block(STREAMINFO, &streaminfo(samples), false));
        file.extend(block(VORBIS_COMMENT, &comments(&tags), true));
        let mut written = 0;
        let mut frame = 0;
        while written < samples {
            let size = BLOCK.min(samples - written);
            file.extend(silence(frame, size));
            written += size;
            frame += 1;
        }
        file
    }
}

/// A metadata block of `kind` holding `body`, marked the last where `last`.
fn block(kind: u8, body: &[u8], last: bool) -> Vec<u8> {
    let length = u32::try_from(body.len()).unwrap_or_default().to_be_bytes();
    let mut held = vec![if last { kind | LAST } else { kind }];
    held.extend_from_slice(length.get(1..).unwrap_or_default());
    held.extend_from_slice(body);
    held
}

/// The STREAMINFO of a file of `samples` per channel, at [`RATE`], two channels of 16 bits,
/// in frames of [`BLOCK`], its frame sizes and signature left unknown.
fn streaminfo(samples: u64) -> Vec<u8> {
    let block = u16::try_from(BLOCK).unwrap_or_default().to_be_bytes();
    let mut info = Vec::with_capacity(34);
    info.extend_from_slice(&block);
    info.extend_from_slice(&block);
    info.extend_from_slice(&[0; 6]);
    let packed = (RATE << 44) | (1 << 41) | (15 << 36) | samples;
    info.extend_from_slice(&packed.to_be_bytes());
    info.extend_from_slice(&[0; 16]);
    info
}

/// A VORBIS_COMMENT body holding `tags`.
fn comments(tags: &[(&str, String)]) -> Vec<u8> {
    let length = |text: &str| u32::try_from(text.len()).unwrap_or_default().to_le_bytes();
    let mut body = length(VENDOR).to_vec();
    body.extend_from_slice(VENDOR.as_bytes());
    body.extend_from_slice(&u32::try_from(tags.len()).unwrap_or_default().to_le_bytes());
    for (name, value) in tags {
        let comment = format!("{name}={value}");
        body.extend_from_slice(&length(&comment));
        body.extend_from_slice(comment.as_bytes());
    }
    body
}

/// The `number`th frame, of `size` samples of silence on each channel.
fn silence(number: u64, size: u64) -> Vec<u8> {
    let full = size == BLOCK;
    let mut frame = SYNC.to_vec();
    frame.push(((if full { FULL_BLOCK } else { SIZED_BLOCK }) << 4) | AT_RATE);
    frame.push(CHANNELS_AND_DEPTH);
    frame.extend(coded(number));
    if !full {
        frame.extend_from_slice(&u16::try_from(size - 1).unwrap_or_default().to_be_bytes());
    }
    frame.push(crc8(&frame));
    frame.extend_from_slice(&SILENT);
    frame.extend_from_slice(&SILENT);
    frame.extend_from_slice(&crc16(&frame).to_be_bytes());
    frame
}

/// `number` written as a frame header writes a frame's number: as UTF-8 writes a code
/// point.
fn coded(number: u64) -> Vec<u8> {
    let byte = |value: u64| u8::try_from(value & 0xFF).unwrap_or_default();
    match number {
        0..=0x7F => vec![byte(number)],
        0x80..=0x7FF => vec![0xC0 | byte(number >> 6), 0x80 | byte(number & 0x3F)],
        0x800..=0xFFFF => vec![
            0xE0 | byte(number >> 12),
            0x80 | byte((number >> 6) & 0x3F),
            0x80 | byte(number & 0x3F),
        ],
        _ => vec![
            0xF0 | byte(number >> 18),
            0x80 | byte((number >> 12) & 0x3F),
            0x80 | byte((number >> 6) & 0x3F),
            0x80 | byte(number & 0x3F),
        ],
    }
}

/// The CRC-8 a frame header ends with.
fn crc8(bytes: &[u8]) -> u8 {
    bytes.iter().fold(0, |crc, byte| {
        (0..8).fold(crc ^ byte, |crc, _| {
            if crc & 0x80 == 0 {
                crc << 1
            } else {
                (crc << 1) ^ CRC8
            }
        })
    })
}

/// The CRC-16 a frame ends with.
fn crc16(bytes: &[u8]) -> u16 {
    bytes.iter().fold(0, |crc, byte| {
        (0..8).fold(crc ^ (u16::from(*byte) << 8), |crc, _| {
            if crc & 0x8000 == 0 {
                crc << 1
            } else {
                (crc << 1) ^ CRC16
            }
        })
    })
}

#[test]
fn a_track_is_a_flac_file_holding_as_many_samples_as_it_lasts() {
    let files = THE_SLIP.files();
    assert_eq!(files.len(), 10);
    let first = files
        .first()
        .map(|file| file.bytes.clone())
        .unwrap_or_default();
    assert_eq!(first.get(..4), Some(MARKER));
    let packed = first
        .get(18..26)
        .and_then(|packed| <[u8; 8]>::try_from(packed).ok())
        .map(u64::from_be_bytes);
    assert_eq!(packed.map(|packed| packed & 0xF_FFFF_FFFF), Some(3_755_511));
    assert_eq!(crc8(b"123456789"), 0xF4);
    assert_eq!(crc16(b"123456789"), 0xFEE8);
    assert_eq!(coded(0x7F), vec![0x7F]);
    assert_eq!(coded(0x80), vec![0xC2, 0x80]);
    assert_eq!(coded(0x800), vec![0xE0, 0xA0, 0x80]);
    assert_eq!(coded(0x1_0000), vec![0xF0, 0x90, 0x80, 0x80]);
}

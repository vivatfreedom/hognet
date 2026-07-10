use crate::HognetSdkError;

use super::support::file_io_error;

#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct Mp4Probe {
    pub(super) has_video: bool,
    pub(super) has_audio: bool,
    pub(super) width: Option<u32>,
    pub(super) height: Option<u32>,
}

pub(super) fn probe_mp4_file(path: &str) -> Result<Mp4Probe, HognetSdkError> {
    let bytes = std::fs::read(path).map_err(file_io_error)?;
    probe_mp4_bytes(&bytes)
}

pub(super) fn probe_mp4_bytes(bytes: &[u8]) -> Result<Mp4Probe, HognetSdkError> {
    let mut found_ftyp = false;
    let mut found_moov = false;
    let mut probe = Mp4Probe {
        has_video: false,
        has_audio: false,
        width: None,
        height: None,
    };

    for mp4_box in Mp4BoxIter::new(bytes) {
        let mp4_box = mp4_box?;
        match mp4_box.name {
            name if name == *b"ftyp" => found_ftyp = true,
            name if name == *b"moov" => {
                found_moov = true;
                parse_moov(mp4_box.payload, &mut probe)?;
            }
            _ => {}
        }
    }

    if !found_ftyp || !found_moov {
        return Err(HognetSdkError::InvalidFileTransfer);
    }

    Ok(probe)
}

#[derive(Clone, Copy, Debug)]
struct Mp4Box<'a> {
    name: [u8; 4],
    payload: &'a [u8],
}

struct Mp4BoxIter<'a> {
    bytes: &'a [u8],
    offset: usize,
}

impl<'a> Mp4BoxIter<'a> {
    fn new(bytes: &'a [u8]) -> Self {
        Self { bytes, offset: 0 }
    }
}

impl<'a> Iterator for Mp4BoxIter<'a> {
    type Item = Result<Mp4Box<'a>, HognetSdkError>;

    fn next(&mut self) -> Option<Self::Item> {
        if self.offset == self.bytes.len() {
            return None;
        }
        if self.bytes.len().saturating_sub(self.offset) < 8 {
            self.offset = self.bytes.len();
            return Some(Err(HognetSdkError::InvalidFileTransfer));
        }

        let box_start = self.offset;
        let size = u32::from_be_bytes(self.bytes[box_start..box_start + 4].try_into().ok()?);
        let name = self.bytes[box_start + 4..box_start + 8].try_into().ok()?;
        let (header_size, box_end) = if size == 1 {
            if self.bytes.len().saturating_sub(box_start) < 16 {
                self.offset = self.bytes.len();
                return Some(Err(HognetSdkError::InvalidFileTransfer));
            }
            let extended_size =
                u64::from_be_bytes(self.bytes[box_start + 8..box_start + 16].try_into().ok()?);
            let Ok(extended_size) = usize::try_from(extended_size) else {
                self.offset = self.bytes.len();
                return Some(Err(HognetSdkError::InvalidFileTransfer));
            };
            (16, box_start.saturating_add(extended_size))
        } else if size == 0 {
            (8, self.bytes.len())
        } else {
            let Ok(size) = usize::try_from(size) else {
                self.offset = self.bytes.len();
                return Some(Err(HognetSdkError::InvalidFileTransfer));
            };
            (8, box_start.saturating_add(size))
        };

        let payload_start = box_start + header_size;
        if box_end > self.bytes.len() || box_end < payload_start {
            self.offset = self.bytes.len();
            return Some(Err(HognetSdkError::InvalidFileTransfer));
        }

        self.offset = box_end;
        Some(Ok(Mp4Box {
            name,
            payload: &self.bytes[payload_start..box_end],
        }))
    }
}

#[derive(Default)]
struct TrackProbe {
    handler_type: Option<[u8; 4]>,
    width: Option<u32>,
    height: Option<u32>,
}

fn parse_moov(bytes: &[u8], probe: &mut Mp4Probe) -> Result<(), HognetSdkError> {
    for mp4_box in Mp4BoxIter::new(bytes) {
        let mp4_box = mp4_box?;
        if mp4_box.name == *b"trak" {
            let track = parse_trak(mp4_box.payload)?;
            apply_track(track, probe);
        }
    }
    Ok(())
}

fn parse_trak(bytes: &[u8]) -> Result<TrackProbe, HognetSdkError> {
    let mut track = TrackProbe::default();

    for mp4_box in Mp4BoxIter::new(bytes) {
        let mp4_box = mp4_box?;
        match mp4_box.name {
            name if name == *b"tkhd" => parse_tkhd(mp4_box.payload, &mut track),
            name if name == *b"mdia" => parse_mdia(mp4_box.payload, &mut track)?,
            _ => {}
        }
    }

    Ok(track)
}

fn parse_mdia(bytes: &[u8], track: &mut TrackProbe) -> Result<(), HognetSdkError> {
    for mp4_box in Mp4BoxIter::new(bytes) {
        let mp4_box = mp4_box?;
        if mp4_box.name == *b"hdlr" && mp4_box.payload.len() >= 12 {
            track.handler_type = Some(
                mp4_box.payload[8..12]
                    .try_into()
                    .map_err(|_| HognetSdkError::InvalidFileTransfer)?,
            );
        }
    }
    Ok(())
}

fn parse_tkhd(bytes: &[u8], track: &mut TrackProbe) {
    if bytes.len() < 8 {
        return;
    }

    let dimension_bytes = &bytes[bytes.len() - 8..];
    let width = u32::from_be_bytes(dimension_bytes[0..4].try_into().unwrap()) >> 16;
    let height = u32::from_be_bytes(dimension_bytes[4..8].try_into().unwrap()) >> 16;
    track.width = Some(width);
    track.height = Some(height);
}

fn apply_track(track: TrackProbe, probe: &mut Mp4Probe) {
    match track.handler_type {
        Some(handler_type) if handler_type == *b"vide" => {
            probe.has_video = true;
            if probe.width.is_none() {
                probe.width = track.width;
            }
            if probe.height.is_none() {
                probe.height = track.height;
            }
        }
        Some(handler_type) if handler_type == *b"soun" => {
            probe.has_audio = true;
        }
        _ => {}
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn accepts_mp4_with_video_audio_and_dimensions() {
        let probe = probe_mp4_bytes(&test_mp4(true, true, Some((480, 480)))).expect("probe mp4");

        assert!(probe.has_video);
        assert!(probe.has_audio);
        assert_eq!(probe.width, Some(480));
        assert_eq!(probe.height, Some(480));
    }

    #[test]
    fn reports_no_audio_for_video_only_fixture() {
        let probe = probe_mp4_bytes(&test_mp4(true, false, Some((480, 480)))).expect("probe mp4");

        assert!(probe.has_video);
        assert!(!probe.has_audio);
        assert_eq!(probe.width, Some(480));
        assert_eq!(probe.height, Some(480));
    }

    #[test]
    fn rejects_invalid_bytes_without_required_top_level_boxes() {
        let error = probe_mp4_bytes(b"not an mp4").expect_err("invalid bytes should fail");

        assert_eq!(error, HognetSdkError::InvalidFileTransfer);
    }

    #[test]
    fn rejects_truncated_header() {
        let error = probe_mp4_bytes(&[0, 0, 0, 8, b'f', b't', b'y'])
            .expect_err("truncated header should fail");

        assert_eq!(error, HognetSdkError::InvalidFileTransfer);
    }

    #[test]
    fn rejects_box_size_smaller_than_header() {
        let mut bytes = 4_u32.to_be_bytes().to_vec();
        bytes.extend_from_slice(b"ftyp");

        let error = probe_mp4_bytes(&bytes).expect_err("undersized box should fail");

        assert_eq!(error, HognetSdkError::InvalidFileTransfer);
    }

    #[test]
    fn rejects_box_size_larger_than_available_bytes() {
        let mut bytes = 20_u32.to_be_bytes().to_vec();
        bytes.extend_from_slice(b"ftyp");

        let error = probe_mp4_bytes(&bytes).expect_err("oversized box should fail");

        assert_eq!(error, HognetSdkError::InvalidFileTransfer);
    }

    #[test]
    fn rejects_malformed_nested_box_without_panicking() {
        let mut malformed_trak = 20_u32.to_be_bytes().to_vec();
        malformed_trak.extend_from_slice(b"trak");
        let mut bytes = box_bytes(b"ftyp", b"isom\0\0\0\0isom");
        bytes.extend_from_slice(&box_bytes(b"moov", &malformed_trak));

        let error = probe_mp4_bytes(&bytes).expect_err("malformed nested box should fail");

        assert_eq!(error, HognetSdkError::InvalidFileTransfer);
    }

    #[cfg(test)]
    fn test_mp4(video: bool, audio: bool, dimensions: Option<(u32, u32)>) -> Vec<u8> {
        let mut bytes = box_bytes(b"ftyp", b"isom\0\0\0\0isom");
        let mut moov_payload = Vec::new();
        if video {
            moov_payload.extend_from_slice(&trak(b"vide", dimensions));
        }
        if audio {
            moov_payload.extend_from_slice(&trak(b"soun", None));
        }
        bytes.extend_from_slice(&box_bytes(b"moov", &moov_payload));
        bytes
    }

    #[cfg(test)]
    fn trak(handler_type: &[u8; 4], dimensions: Option<(u32, u32)>) -> Vec<u8> {
        let mut payload = Vec::new();
        if let Some((width, height)) = dimensions {
            payload.extend_from_slice(&tkhd(width, height));
        }
        payload.extend_from_slice(&box_bytes(b"mdia", &hdlr(handler_type)));
        box_bytes(b"trak", &payload)
    }

    #[cfg(test)]
    fn tkhd(width: u32, height: u32) -> Vec<u8> {
        let mut payload = vec![0; 84];
        payload.extend_from_slice(&(width << 16).to_be_bytes());
        payload.extend_from_slice(&(height << 16).to_be_bytes());
        box_bytes(b"tkhd", &payload)
    }

    #[cfg(test)]
    fn box_bytes(name: &[u8; 4], payload: &[u8]) -> Vec<u8> {
        let size = u32::try_from(payload.len() + 8).unwrap();
        let mut bytes = size.to_be_bytes().to_vec();
        bytes.extend_from_slice(name);
        bytes.extend_from_slice(payload);
        bytes
    }

    #[cfg(test)]
    fn hdlr(handler_type: &[u8; 4]) -> Vec<u8> {
        let mut payload = vec![0; 8];
        payload.extend_from_slice(handler_type);
        payload.extend_from_slice(&[0; 12]);
        box_bytes(b"hdlr", &payload)
    }
}

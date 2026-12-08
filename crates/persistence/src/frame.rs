use std::{
    fs::File,
    io::{BufReader, Read, Seek, SeekFrom, Take},
    os::unix::fs::FileExt,
};

use engine::persistence::JournalError;

use crate::files::{Entry, io_error};

pub(crate) const PREFIX: usize = 20;

pub(crate) struct Frame<'a> {
    pub sequence: u64,
    pub payload: &'a [u8],
    pub size: usize,
}

pub(crate) fn encode(sequence: u64, payload: &[u8]) -> Result<Vec<u8>, JournalError> {
    let length = u32::try_from(payload.len())
        .map_err(|_| JournalError::Encoding)?
        .to_le_bytes();
    let sequence = sequence.to_le_bytes();
    let checksum = crc32c([length.as_slice(), &sequence, payload]).to_le_bytes();
    let mut bytes = Vec::with_capacity(PREFIX + payload.len());
    bytes.extend(length);
    bytes.extend(checksum);
    bytes.extend(sequence);
    bytes.extend(length.map(|byte| !byte));
    bytes.extend(payload);
    Ok(bytes)
}

pub(crate) enum ReadFrame<'a> {
    End,
    Complete(Frame<'a>),
    Damaged(&'static str),
}

pub(crate) struct Reader<'a> {
    entry: &'a Entry,
    input: Take<BufReader<File>>,
    size: u64,
    payload: Vec<u8>,
    pub offset: usize,
}

impl<'a> Reader<'a> {
    pub fn open(entry: &'a Entry) -> Result<Self, JournalError> {
        let input = entry.open()?;
        let size = input
            .metadata()
            .map_err(|error| io_error(&entry.path, "stat", error))?
            .len();
        Ok(Self {
            entry,
            input: BufReader::new(input).take(size),
            size,
            payload: Vec::new(),
            offset: 0,
        })
    }

    pub fn next(&mut self, expected: u64) -> Result<ReadFrame<'_>, JournalError> {
        let offset = self.offset;
        let remaining = self.input.limit();
        if remaining == 0 {
            return Ok(ReadFrame::End);
        }
        if remaining < PREFIX as u64 {
            return Ok(ReadFrame::Damaged("incomplete frame prefix"));
        }
        let corrupt = |detail| self.entry.corrupt(offset, expected, detail);
        let read_error = |error| io_error(&self.entry.path, "read", error);
        let mut prefix = [0; PREFIX];
        self.input.read_exact(&mut prefix).map_err(read_error)?;
        let Some(prefix) = Prefix::read(&prefix) else {
            return Ok(ReadFrame::Damaged("invalid frame length check"));
        };
        let size = prefix.size();
        let remaining = self.input.limit();
        if size as u64 > remaining {
            return Ok(ReadFrame::Damaged("incomplete frame payload"));
        }
        self.payload.clear();
        (&mut self.input)
            .take(size as u64)
            .read_to_end(&mut self.payload)
            .map_err(read_error)?;
        if self.payload.len() != size {
            return Err(corrupt("file shortened while reading frame"));
        }
        match prefix.frame(&self.payload) {
            Some(frame) => {
                self.offset += PREFIX + size;
                Ok(ReadFrame::Complete(frame))
            }
            None => Ok(ReadFrame::Damaged("frame checksum mismatch")),
        }
    }

    pub fn has_later_frame(&mut self, expected: u64) -> Result<bool, JournalError> {
        let start = self.offset as u64 + 1;
        if self.size - start < PREFIX as u64 {
            return Ok(false);
        }
        let read_error = |error| io_error(&self.entry.path, "scan damaged log", error);
        let file = self.input.get_mut();
        let candidates = file.get_ref().try_clone().map_err(read_error)?;
        file.seek(SeekFrom::Start(start)).map_err(read_error)?;
        let mut reader = file.take(self.size - start);
        let mut window = [0; PREFIX];
        reader
            .read_exact(&mut window[..PREFIX - 1])
            .map_err(read_error)?;
        for (index, byte) in (&mut reader).bytes().enumerate() {
            window[PREFIX - 1] = byte.map_err(read_error)?;
            let payload = start + index as u64 + PREFIX as u64;
            if let Some(prefix) = Prefix::read(&window)
                && prefix.sequence() > expected
                && prefix.size() as u64 <= self.size - payload
                && prefix
                    .checksum_at(&candidates, payload)
                    .map_err(read_error)?
            {
                return Ok(true);
            }
            window.rotate_left(1);
        }
        Ok(false)
    }

    pub fn has_more(&self) -> bool {
        self.input.limit() > 0
    }
}

struct Prefix<'a> {
    length: &'a [u8; 4],
    checksum: &'a [u8; 4],
    sequence: &'a [u8; 8],
}

impl<'a> Prefix<'a> {
    fn read(bytes: &'a [u8; PREFIX]) -> Option<Self> {
        let (length, rest) = bytes.split_first_chunk::<4>()?;
        let (checksum, rest) = rest.split_first_chunk::<4>()?;
        let (sequence, check) = rest.split_first_chunk::<8>()?;
        (length.map(|byte| !byte) == check).then_some(Self {
            length,
            checksum,
            sequence,
        })
    }

    fn sequence(&self) -> u64 {
        u64::from_le_bytes(*self.sequence)
    }

    fn size(&self) -> usize {
        u32::from_le_bytes(*self.length) as usize
    }

    fn checksum_at(&self, file: &File, mut offset: u64) -> std::io::Result<bool> {
        let mut crc = update_crc32c(update_crc32c(!0, self.length), self.sequence);
        let mut remaining = self.size();
        let mut buffer = [0; 8192];
        while remaining > 0 {
            let length = remaining.min(buffer.len());
            file.read_exact_at(&mut buffer[..length], offset)?;
            crc = update_crc32c(crc, &buffer[..length]);
            remaining -= length;
            offset += length as u64;
        }
        Ok(u32::from_le_bytes(*self.checksum) == !crc)
    }

    fn frame<'b>(&self, payload: &'b [u8]) -> Option<Frame<'b>> {
        let checksum = crc32c([self.length.as_slice(), self.sequence, payload]);
        (u32::from_le_bytes(*self.checksum) == checksum).then_some(Frame {
            sequence: self.sequence(),
            payload,
            size: PREFIX + payload.len(),
        })
    }
}

#[cfg(test)]
pub(crate) fn read(bytes: &[u8]) -> Option<Frame<'_>> {
    let (prefix, rest) = bytes.split_first_chunk::<PREFIX>()?;
    let prefix = Prefix::read(prefix)?;
    let payload = rest.get(..prefix.size())?;
    prefix.frame(payload)
}

const CRC_TABLE: [u32; 256] = {
    let mut table = [0; 256];
    let mut index = 0;
    while index < table.len() {
        let mut crc = index as u32;
        let mut bit = 0;
        while bit < 8 {
            crc = (crc >> 1) ^ (0x82f6_3b78 & 0_u32.wrapping_sub(crc & 1));
            bit += 1;
        }
        table[index] = crc;
        index += 1;
    }
    table
};

fn crc32c<'a>(parts: impl IntoIterator<Item = &'a [u8]>) -> u32 {
    !parts.into_iter().fold(!0, update_crc32c)
}

fn update_crc32c(mut crc: u32, part: &[u8]) -> u32 {
    for &byte in part {
        crc = (crc >> 8) ^ CRC_TABLE[((crc as u8) ^ byte) as usize];
    }
    crc
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn crc32c_known_vectors() {
        assert_eq!(crc32c([b"".as_slice()]), 0);
        assert_eq!(crc32c([b"1234".as_slice(), b"56789"]), 0xe306_9283);
        assert_eq!(crc32c([[0; 32].as_slice()]), 0x8a91_36aa);
        assert_eq!(crc32c([[255; 32].as_slice()]), 0x62a8_ab43);
    }
}

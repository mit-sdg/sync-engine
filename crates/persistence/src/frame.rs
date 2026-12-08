use std::{
    fs::File,
    io::{Read, Take},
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
    Torn(&'static str),
    Invalid(&'static str),
}

pub(crate) struct Reader<'a> {
    entry: &'a Entry,
    input: Take<File>,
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
            input: input.take(size),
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
            return Ok(ReadFrame::Torn("incomplete frame prefix"));
        }
        let corrupt = |detail| self.entry.corrupt(offset, expected, detail);
        let read_error = |error| io_error(&self.entry.path, "read", error);
        let mut prefix = [0; PREFIX];
        self.input.read_exact(&mut prefix).map_err(read_error)?;
        let Some(prefix) = Prefix::read(&prefix) else {
            return Ok(ReadFrame::Invalid("invalid frame length check"));
        };
        let size = prefix.size();
        let remaining = self.input.limit();
        if size as u64 > remaining {
            return Ok(if prefix.sequence() == expected {
                ReadFrame::Torn("incomplete frame payload")
            } else {
                ReadFrame::Invalid("incomplete frame with unexpected sequence")
            });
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
            None if size as u64 == remaining && prefix.sequence() == expected => {
                Ok(ReadFrame::Torn("frame checksum mismatch"))
            }
            None => Ok(ReadFrame::Invalid("frame checksum mismatch")),
        }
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

const TABLES: [[u32; 256]; 8] = {
    let mut tables = [[0; 256]; 8];
    let mut index = 0;
    while index < 256 {
        let mut crc = index as u32;
        let mut bit = 0;
        while bit < 8 {
            crc = (crc >> 1) ^ (0x82f6_3b78 & 0_u32.wrapping_sub(crc & 1));
            bit += 1;
        }
        tables[0][index] = crc;
        index += 1;
    }
    let mut table = 1;
    while table < tables.len() {
        let mut index = 0;
        while index < 256 {
            let crc = tables[table - 1][index];
            tables[table][index] = (crc >> 8) ^ tables[0][(crc & 0xff) as usize];
            index += 1;
        }
        table += 1;
    }
    tables
};

fn crc32c<'a>(parts: impl IntoIterator<Item = &'a [u8]>) -> u32 {
    let mut crc = !0;
    for part in parts {
        let (words, rest) = part.as_chunks::<8>();
        for word in words {
            let [a, b, c, d, e, f, g, h] = (u64::from_le_bytes(*word) ^ u64::from(crc))
                .to_le_bytes()
                .map(usize::from);
            crc = TABLES[7][a]
                ^ TABLES[6][b]
                ^ TABLES[5][c]
                ^ TABLES[4][d]
                ^ TABLES[3][e]
                ^ TABLES[2][f]
                ^ TABLES[1][g]
                ^ TABLES[0][h];
        }
        for &byte in rest {
            crc = (crc >> 8) ^ TABLES[0][((crc as u8) ^ byte) as usize];
        }
    }
    !crc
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

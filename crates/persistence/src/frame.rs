use engine::persistence::JournalError;

pub(crate) const PREFIX: usize = 16;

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
    bytes.extend(payload);
    Ok(bytes)
}

pub(crate) fn read(bytes: &[u8]) -> Result<Frame<'_>, &'static str> {
    let (length, rest) = bytes
        .split_first_chunk::<4>()
        .ok_or("incomplete frame length")?;
    let (checksum, rest) = rest
        .split_first_chunk::<4>()
        .ok_or("incomplete frame checksum")?;
    let (sequence, rest) = rest
        .split_first_chunk::<8>()
        .ok_or("incomplete frame sequence")?;
    let size = u32::from_le_bytes(*length) as usize;
    let payload = rest.get(..size).ok_or("incomplete frame payload")?;
    if u32::from_le_bytes(*checksum) != crc32c([length.as_slice(), sequence, payload]) {
        return Err("frame checksum mismatch");
    }
    Ok(Frame {
        sequence: u64::from_le_bytes(*sequence),
        payload,
        size: PREFIX + size,
    })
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

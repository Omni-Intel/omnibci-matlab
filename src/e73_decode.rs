//! Offline E73 BLE.1 V3 envelopes. SDK 0.6.1's live decoder is private and
//! requires an initial ACK cursor. A complete capture can instead be ordered
//! by block ID before passing the inner records to the SDK's STM32 parser.
use omnibci_sdk::protocol::crc16_ccitt;

const MAGIC: &[u8] = &[0xb1, 0x4b, 3];
const HEADER: usize = 20;
const OVERHEAD: usize = HEADER + 2;

fn sealed(packet: &[u8]) -> bool {
    let (body, crc) = packet.split_at(packet.len() - 2);
    crc16_ccitt(body).to_le_bytes() == crc
}

#[derive(Debug, Default)]
pub(crate) struct Capture {
    pub records: Vec<u8>,
    pub crc_errors: u64,
    pub sync_drop: u64,
}

pub(crate) fn unwrap_capture(mut bytes: &[u8]) -> Result<Capture, String> {
    let mut capture = Capture::default();
    let mut session = None;
    let mut origin = None;
    let mut records = Vec::new();
    while bytes.len() >= OVERHEAD {
        if !bytes.starts_with(MAGIC) {
            capture.sync_drop += 1;
            bytes = &bytes[1..];
            continue;
        }
        let size = OVERHEAD + usize::from(u16::from_le_bytes([bytes[18], bytes[19]]));
        // Resynchronize only at another envelope, never at an inner frame.
        if size > OVERHEAD + 128 || size > bytes.len() {
            capture.sync_drop += 1;
            bytes = &bytes[1..];
            continue;
        }
        if !sealed(&bytes[..size]) {
            capture.crc_errors += 1;
            bytes = &bytes[1..];
            continue;
        }
        let (packet, rest) = bytes.split_at(size);
        bytes = rest;
        // Ignore loss markers and control replies. Missing records remain gaps.
        if packet[3] & !1 != 0 || packet[16] != 1 {
            continue;
        }
        let raw = &packet[HEADER..size - 2];
        let valid = match packet[17] {
            1 => {
                raw.len() == 128
                    && raw.starts_with(&[0xa5, 0x5a, 3, 1])
                    && packet[12..16] == raw[4..8]
                    && raw[123] <= 4
                    && raw[124] <= 2
                    && raw[125] == 4
            }
            2 => {
                raw.len() == 48 && raw.starts_with(&[0xa5, 0x5a, 1, 2]) && packet[12..16] == [0; 4]
            }
            _ => continue,
        };
        if raw.len() >= 2 && !sealed(raw) {
            capture.crc_errors += 1;
            continue;
        }
        if !valid {
            capture.sync_drop += size as u64;
            continue;
        }
        let current = &packet[4..8];
        if *session.get_or_insert(current) != current {
            return Err("decode E73 BLE sessions separately".into());
        }
        let id = u32::from_le_bytes(packet[8..12].try_into().unwrap());
        // Signed distances preserve order across u32 wrap for captures shorter
        // than half the ID space, including retransmissions before the first ID.
        let offset = id.wrapping_sub(*origin.get_or_insert(id)) as i32;
        records.push((offset, raw));
    }
    records.sort_unstable_by_key(|&(offset, _)| offset);
    if let (Some(first), Some(last)) = (records.first(), records.last())
        && last.0.abs_diff(first.0) >= 1 << 31
    {
        return Err("ambiguous E73 BLE block order".into());
    }
    if records
        .windows(2)
        .any(|w| w[0].0 == w[1].0 && w[0].1 != w[1].1)
    {
        return Err("conflicting E73 BLE block payloads".into());
    }
    records.dedup_by_key(|(offset, _)| *offset);
    capture.records = Vec::with_capacity(records.iter().map(|(_, raw)| raw.len()).sum());
    for (_, raw) in records {
        capture.records.extend_from_slice(raw);
    }
    Ok(capture)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn seal(mut body: Vec<u8>) -> Vec<u8> {
        let crc = crc16_ccitt(&body).to_le_bytes();
        body.extend_from_slice(&crc);
        body
    }

    fn stm32_data_record(seq: u32, rate_code: u8) -> Vec<u8> {
        let mut raw = vec![0u8; 126];
        raw[0..4].copy_from_slice(&[0xa5, 0x5a, 3, 1]);
        raw[4..8].copy_from_slice(&seq.to_le_bytes());
        raw[123] = 0; // mode
        raw[124] = rate_code;
        raw[125] = 4; // chips
        seal(raw)
    }

    fn wrap_envelope(
        session: u32,
        block_id: u32,
        seq: u32,
        record_type: u8,
        raw: &[u8],
    ) -> Vec<u8> {
        let mut env = Vec::with_capacity(HEADER + raw.len() + 2);
        env.extend_from_slice(MAGIC);
        env.push(0); // flags
        env.extend_from_slice(&session.to_le_bytes());
        env.extend_from_slice(&block_id.to_le_bytes());
        env.extend_from_slice(&seq.to_le_bytes());
        env.push(1); // payload kind: record
        env.push(record_type);
        env.extend_from_slice(&(raw.len() as u16).to_le_bytes());
        env.extend_from_slice(raw);
        seal(env)
    }

    #[test]
    fn unwraps_reorders_and_deduplicates_envelopes() {
        let r1 = stm32_data_record(1, 0);
        let r2 = stm32_data_record(2, 0);
        let mut stream = Vec::new();
        stream.extend_from_slice(&[0x00, 0xff]); // noise
        stream.extend_from_slice(&wrap_envelope(7, 2, 2, 1, &r2));
        stream.extend_from_slice(&wrap_envelope(7, 1, 1, 1, &r1));
        stream.extend_from_slice(&wrap_envelope(7, 1, 1, 1, &r1)); // duplicate
        let unwrapped = unwrap_capture(&stream).unwrap();
        let mut expected = Vec::new();
        expected.extend_from_slice(&r1);
        expected.extend_from_slice(&r2);
        assert_eq!(unwrapped.records, expected);
        assert_eq!(unwrapped.sync_drop, 2);
        assert_eq!(unwrapped.crc_errors, 0);
    }

    #[test]
    fn rejects_mixed_sessions_and_conflicting_payloads() {
        let r1 = stm32_data_record(1, 0);
        let r2 = stm32_data_record(2, 0);
        let mut mixed = wrap_envelope(1, 1, 1, 1, &r1);
        mixed.extend_from_slice(&wrap_envelope(2, 2, 2, 1, &r2));
        assert!(unwrap_capture(&mixed).unwrap_err().contains("sessions"));

        let mut conflict = wrap_envelope(1, 1, 1, 1, &r1);
        conflict.extend_from_slice(&wrap_envelope(1, 1, 2, 1, &r2));
        assert!(
            unwrap_capture(&conflict)
                .unwrap_err()
                .contains("conflicting")
        );
    }
}

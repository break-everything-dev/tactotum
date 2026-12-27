//! H.264 comes from the phone as a row of units with a mark before each (Annex B). In a file, each unit has its
//! length before it instead, and the parameter sets, without which nothing can be decoded, stand in the head.
//!
//! We leave them in the frames as well: there are new ones when the phone has been turned, and not every player looks
//! for them in the head a second time.

const SPS: u8 = 7;
const PPS: u8 = 8;
/// Marks where one frame ends. Files do not need it.
const DELIMITER: u8 = 9;

/// Splits Annex B into its units, without the marks.
pub(crate) fn units(bytes: &[u8]) -> Vec<&[u8]> {
    let mut starts = Vec::new();
    let mut at = 0;
    while at + 3 <= bytes.len() {
        if bytes[at + 2] > 1 {
            at += 3; // None of the next three places can be the beginning of a mark.
        } else if bytes[at] == 0 && bytes[at + 1] == 0 && bytes[at + 2] == 1 {
            starts.push(at + 3);
            at += 3;
        } else {
            at += 1;
        }
    }
    let ends = starts.iter().skip(1).map(|start| start - 3).chain([bytes.len()]);
    starts
        .iter()
        .zip(ends)
        .map(|(start, end)| {
            // Zeros before a mark belong to nobody.
            let unit = &bytes[*start..end];
            let used = unit.iter().rposition(|byte| *byte != 0).map_or(0, |last| last + 1);
            &unit[..used]
        })
        .filter(|unit| !unit.is_empty())
        .collect()
}

/// A frame taken apart.
#[derive(Debug, Default)]
pub(crate) struct Parts {
    /// The parameter sets as the head of a file wants them (`avcC`), if the frame has any.
    pub parameters: Option<Vec<u8>>,
    /// The frame itself, each unit with its length before it.
    pub frame: Vec<u8>,
}

/// Takes a frame apart.
pub(crate) fn take_apart(bytes: &[u8]) -> Parts {
    let (mut sps, mut pps, mut frame) = (Vec::new(), Vec::new(), Vec::with_capacity(bytes.len() + 16));
    for unit in units(bytes) {
        match unit[0] & 0x1f {
            SPS => sps.push(unit),
            PPS => pps.push(unit),
            DELIMITER => continue,
            _ => {}
        }
        frame.extend((unit.len() as u32).to_be_bytes());
        frame.extend(unit);
    }
    Parts { parameters: describe(&sps, &pps), frame }
}

/// `avcC`: which H.264 it is, that lengths have four bytes, and the parameter sets.
fn describe(sps: &[&[u8]], pps: &[&[u8]]) -> Option<Vec<u8>> {
    let first = sps.first().filter(|first| first.len() >= 4)?;
    if pps.is_empty() {
        return None;
    }
    let mut parameters = vec![1, first[1], first[2], first[3], 0xff, 0xe0 | (sps.len() as u8 & 0x1f)];
    let mut add = |unit: &[u8]| {
        parameters.extend((unit.len() as u16).to_be_bytes());
        parameters.extend(unit);
    };
    for unit in sps {
        add(unit);
    }
    parameters.push(pps.len() as u8);
    for unit in pps {
        parameters.extend((unit.len() as u16).to_be_bytes());
        parameters.extend(*unit);
    }
    if matches!(first[1], 100 | 110 | 122 | 144) {
        // The higher profiles say here what we know anyway: 4:2:0 with 8 bits, no further parameter sets.
        parameters.extend([0xfd, 0xf8, 0xf8, 0]);
    }
    Some(parameters)
}

/// The parameter sets in Annex B form again, or `None` if this is not `avcC`.
pub(crate) fn parameters_in_annex_b(parameters: &[u8]) -> Option<Vec<u8>> {
    let mut rest = parameters.get(5..)?;
    let mut all = Vec::new();
    for mask in [0x1f, 0xff] {
        let (count, after) = rest.split_first()?;
        rest = after;
        for _ in 0..count & mask {
            let length = usize::from(u16::from_be_bytes(rest.get(..2)?.try_into().ok()?));
            all.extend([0, 0, 0, 1]);
            all.extend(rest.get(2..2 + length)?);
            rest = &rest[2 + length..];
        }
    }
    Some(all)
}

/// A frame brings its own parameter sets.
pub(crate) fn has_parameters(frame: &[u8]) -> bool {
    frame.get(4).is_some_and(|first| first & 0x1f == SPS)
}

/// Turns the lengths of a frame back into marks. What cannot be right is left out.
pub(crate) fn frame_in_annex_b(frame: &[u8], out: &mut Vec<u8>) {
    let mut rest = frame;
    while let Some((length, after)) = rest.split_first_chunk::<4>() {
        let Some(unit) = after.get(..u32::from_be_bytes(*length) as usize) else { return };
        out.extend([0, 0, 0, 1]);
        out.extend(unit);
        rest = &after[unit.len()..];
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const KEY: &[u8] = b"\0\0\0\x01\x67\x64\0\x1f\xac\0\0\0\x01\x68\xee\x3c\0\0\x01\x65\x88\0\0\x03\x01\x80";

    #[test]
    fn units_are_found_with_short_and_long_marks() {
        let units = units(KEY);
        assert_eq!(units, [b"\x67\x64\0\x1f\xac".as_slice(), b"\x68\xee\x3c", b"\x65\x88\0\0\x03\x01\x80"]);
        assert_eq!(super::units(b"\0\0"), [] as [&[u8]; 0]);
        assert_eq!(super::units(b"no marks at all"), [] as [&[u8]; 0]);
    }

    #[test]
    fn a_frame_survives_being_taken_apart_and_put_together() {
        let parts = take_apart(KEY);
        let parameters = parts.parameters.unwrap();
        assert_eq!(&parameters[..4], [1, 0x64, 0, 0x1f]);
        assert_eq!(units(&parameters_in_annex_b(&parameters).unwrap()), units(KEY)[..2]);
        assert!(has_parameters(&parts.frame));
        let mut whole = Vec::new();
        frame_in_annex_b(&parts.frame, &mut whole);
        assert_eq!(units(&whole), units(KEY));
    }

    #[test]
    fn a_frame_without_parameter_sets_has_none() {
        let parts = take_apart(b"\0\0\0\x01\x09\x10\0\0\0\x01\x41\x9a");
        assert!(parts.parameters.is_none() && !has_parameters(&parts.frame));
        assert_eq!(parts.frame, b"\0\0\0\x02\x41\x9a");
    }

    #[test]
    fn damaged_parameter_sets_are_noticed() {
        assert_eq!(parameters_in_annex_b(b""), None);
        assert_eq!(parameters_in_annex_b(&[1, 100, 0, 31, 0xff, 0xe1, 0xff, 0xff, 1]), None);
        let mut out = Vec::new();
        frame_in_annex_b(b"\xff\xff\xff\xff\x01", &mut out);
        assert_eq!(out, []);
    }
}

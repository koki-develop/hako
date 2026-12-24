//! Tells an image that broke off, such as a download that did not finish, from a whole
//! one, in the forms that Claude takes. ImageIO cannot: it says that an image is complete
//! whenever it was given all of the data at once.
//!
//! It goes from part to part as the specification of each form has them, so what is in a
//! part is not taken for the end. What follows the end says nothing: some phones add a
//! film there.

/// False for data in any other form.
pub fn is_whole(data: &[u8]) -> bool {
    let end = match data {
        [0x89, b'P', b'N', b'G', _, _, _, _, chunks @ ..] => png(chunks),
        [0xff, 0xd8, segments @ ..] => jpeg(segments),
        [b'G', b'I', b'F', b'8', ..] => gif(data),
        [b'R', b'I', b'F', b'F', a, b, c, d, rest @ ..] => {
            let length = usize::try_from(u32::from_le_bytes([*a, *b, *c, *d]));
            length.ok().and_then(|length| rest.get(length..))
        }
        _ => None,
    };
    end.is_some()
}

// Each gives what follows the end, and None when there is no end.

fn png(mut chunks: &[u8]) -> Option<&[u8]> {
    loop {
        let (length, chunk) = chunks.split_first_chunk()?;
        let (kind, chunk) = chunk.split_first_chunk::<4>()?;
        let length = usize::try_from(u32::from_be_bytes(*length)).ok()?;
        // And a checksum of four bytes.
        chunks = chunk.get(length..)?.get(4..)?;
        if kind == b"IEND" {
            return Some(chunks);
        }
    }
}

fn jpeg(mut segments: &[u8]) -> Option<&[u8]> {
    // One of them can hold a small image that has an end of its own.
    while let [0xff, kind, high, low, ..] = segments {
        if *kind == 0xda {
            // The image itself has no such two bytes in it.
            let end = segments.windows(2).position(|two| two == [0xff, 0xd9])?;
            return segments.get(end + 2..);
        }
        let length = u16::from_be_bytes([*high, *low]);
        segments = segments.get(2 + usize::from(length)..)?;
    }
    None
}

fn gif(data: &[u8]) -> Option<&[u8]> {
    let mut blocks = data.get(13 + colors(*data.get(10)?)..)?;
    loop {
        blocks = match blocks {
            [b';', rest @ ..] => return Some(rest),
            [b'!', _, rest @ ..] => after_pieces(rest)?,
            // One of its images: where it is, its colors, a byte and what it shows.
            [b',', ..] => after_pieces(blocks.get(11 + colors(*blocks.get(9)?)..)?)?,
            _ => return None,
        };
    }
}

/// How many bytes the table of colors has that this byte tells of.
fn colors(packed: u8) -> usize {
    if packed & 0x80 == 0 {
        0
    } else {
        3 << ((packed & 7) + 1)
    }
}

/// What follows the pieces that a block of a GIF ends in. The last is empty.
fn after_pieces(mut pieces: &[u8]) -> Option<&[u8]> {
    loop {
        let (length, rest) = pieces.split_first()?;
        pieces = rest.get(usize::from(*length)..)?;
        if *length == 0 {
            return Some(pieces);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Small ones, each with what an end is in it before its own.
    const WHOLE: [&[u8]; 4] = [
        b"\x89PNG\r\n\x1a\n\0\0\0\x0ctEXt\0\0\0\0IEND\xae\x42\x60\x82CRC.\
            \0\0\0\0IEND\xae\x42\x60\x82",
        b"\xff\xd8\xff\xe1\0\x07.\xff\xd9..\xff\xda\0\x03.image\xff\0\xff\xd9",
        // With colors for all images, an extension, and an image with its own colors.
        b"GIF89a\x01\0\x01\0\x80\0\0rgbrgb!\xf9\x02\0;\0,\0\0\0\0\x01\0\x01\0\x80rgbrgb\
            \x02\x02\0;\0;",
        b"RIFF\x08\0\0\0WEBPVP8 ",
    ];

    #[test]
    fn an_image_is_whole_only_with_its_own_end() {
        for whole in WHOLE {
            assert!(is_whole(whole), "{}", whole.escape_ascii());
            for length in 0..whole.len() {
                let broken = &whole[..length];
                assert!(!is_whole(broken), "{}", broken.escape_ascii());
            }
        }
        assert!(!is_whole(b"II*\0"));
    }

    #[test]
    fn what_follows_the_end_says_nothing() {
        for whole in WHOLE {
            for more in [&b"\0"[..], b"a film"] {
                assert!(
                    is_whole(&[whole, more].concat()),
                    "{}",
                    whole.escape_ascii()
                );
            }
        }
    }
}

//! The picture files a cover can be made of (COV-02).

/// A format of a picture file, told by its first bytes and never by its name.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum PictureKind {
    /// PNG.
    Png,
    /// JPEG.
    Jpeg,
    /// WebP.
    Webp,
}

impl PictureKind {
    /// Every format, in the order a file chooser names them.
    pub const ALL: [Self; 3] = [Self::Png, Self::Jpeg, Self::Webp];

    /// The format of the file that `bytes` are; `None` for any other file.
    #[must_use]
    pub fn of(bytes: &[u8]) -> Option<Self> {
        if bytes.starts_with(b"\x89PNG\r\n\x1a\n") {
            return Some(Self::Png);
        }
        if bytes.starts_with(&[0xff, 0xd8, 0xff]) {
            return Some(Self::Jpeg);
        }
        let is_webp = bytes.starts_with(b"RIFF") && bytes.get(8..12) == Some(b"WEBP");
        is_webp.then_some(Self::Webp)
    }

    /// The end of the file name, without a dot.
    #[must_use]
    pub fn extension(self) -> &'static str {
        match self {
            Self::Png => "png",
            Self::Jpeg => "jpg",
            Self::Webp => "webp",
        }
    }

    /// The media type (MIME).
    #[must_use]
    pub fn media_type(self) -> &'static str {
        match self {
            Self::Png => "image/png",
            Self::Jpeg => "image/jpeg",
            Self::Webp => "image/webp",
        }
    }
}

#[cfg(test)]
mod tests {
    use super::PictureKind;

    #[test]
    fn a_picture_is_told_by_its_first_bytes() {
        let cases: [(&[u8], Option<PictureKind>); 6] = [
            (b"\x89PNG\r\n\x1a\nrest", Some(PictureKind::Png)),
            (b"\xff\xd8\xff\xe0rest", Some(PictureKind::Jpeg)),
            (b"RIFF\0\0\0\0WEBPVP8 ", Some(PictureKind::Webp)),
            (b"RIFF\0\0\0\0WAVEfmt ", None),
            (b"<svg/>", None),
            (b"", None),
        ];
        for (bytes, kind) in cases {
            assert_eq!(PictureKind::of(bytes), kind, "{bytes:?}");
        }
    }
}

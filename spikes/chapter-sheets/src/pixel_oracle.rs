//! Edge and ink-row detection on a rendered RGBA buffer.
//!
//! The oracle reads only pixels, so it is independent of the drawing code's
//! own geometry. All row numbers are pixel rows from the top; ranges are
//! half-open: `[sheet_top, sheet_bottom)` and `[first_ink, last_ink)`.

/// Borrowed RGBA8 image; `stride` is the byte distance between rows.
pub struct Rgba<'a> {
    pub data: &'a [u8],
    pub width: usize,
    pub height: usize,
    pub stride: usize,
}

/// Rows observed for one sheet. A sheet without ink has
/// `first_ink == last_ink == sheet_top` (an empty range, no phantom row).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ObservedChapter {
    pub sheet_top: usize,
    pub sheet_bottom: usize,
    pub first_ink: usize,
    pub last_ink: usize,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum OracleError {
    /// No row contains the sheet colour.
    NoSheetFound,
    /// A row has ink pixels but no sheet pixel and no sheet is open above it.
    InkOutsideSheet { row: usize },
    /// Stride smaller than one row of pixels, or data shorter than the image.
    UnevenBuffer,
}

/// Finds the sheets of an image, top to bottom.
///
/// A sheet is a run of consecutive rows holding at least one `sheet` pixel;
/// a row holding none (desk, shadow) ends it. A row of only ink inside an open
/// sheet still belongs to it. `desk` is not consulted: the sheet edge shadow
/// makes the desk colour an unreliable delimiter, so the sheet colour alone
/// decides.
///
/// # Errors
/// [`OracleError::UnevenBuffer`] for an inconsistent buffer,
/// [`OracleError::InkOutsideSheet`] for the first stray ink row,
/// [`OracleError::NoSheetFound`] if no sheet pixel exists.
pub fn observe(
    image: &Rgba<'_>,
    sheet: [u8; 3],
    _desk: [u8; 3],
    ink: [u8; 3],
) -> Result<Vec<ObservedChapter>, OracleError> {
    let row_bytes = image.width * 4;
    let needed = match image.height {
        0 => 0,
        height => (height - 1) * image.stride + row_bytes,
    };
    if image.stride < row_bytes || image.data.len() < needed {
        return Err(OracleError::UnevenBuffer);
    }

    let mut found = Vec::new();
    // Sheet currently open: (top row, first ink row, one past the last ink row).
    let mut open: Option<(usize, Option<usize>, usize)> = None;
    for row in 0..image.height {
        let pixels = &image.data[row * image.stride..row * image.stride + row_bytes];
        let has_sheet = pixels.as_chunks::<4>().0.iter().any(|p| p[..3] == sheet);
        let has_ink = pixels.as_chunks::<4>().0.iter().any(|p| p[..3] == ink);
        if !has_sheet && !(has_ink && open.is_some()) {
            if has_ink {
                return Err(OracleError::InkOutsideSheet { row });
            }
            if let Some((top, first_ink, last_ink)) = open.take() {
                found.push(close_sheet(top, row, first_ink, last_ink));
            }
            continue;
        }
        let (_, first_ink, last_ink) = open.get_or_insert((row, None, row));
        if has_ink {
            first_ink.get_or_insert(row);
            *last_ink = row + 1;
        }
    }
    if let Some((top, first_ink, last_ink)) = open {
        found.push(close_sheet(top, image.height, first_ink, last_ink));
    }
    if found.is_empty() {
        return Err(OracleError::NoSheetFound);
    }
    Ok(found)
}

fn close_sheet(
    top: usize,
    bottom: usize,
    first_ink: Option<usize>,
    last_ink: usize,
) -> ObservedChapter {
    match first_ink {
        Some(first) => ObservedChapter {
            sheet_top: top,
            sheet_bottom: bottom,
            first_ink: first,
            last_ink,
        },
        None => ObservedChapter {
            sheet_top: top,
            sheet_bottom: bottom,
            first_ink: top,
            last_ink: top,
        },
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const DESK: [u8; 3] = [10, 10, 10];
    const SHEET: [u8; 3] = [250, 250, 250];
    const INK: [u8; 3] = [0, 0, 0];
    const W: usize = 20;
    const H: usize = 60;

    fn canvas(stride: usize) -> Vec<u8> {
        let mut data = vec![0u8; stride * H];
        for pixel in data.as_chunks_mut::<4>().0 {
            pixel.copy_from_slice(&[DESK[0], DESK[1], DESK[2], 255]);
        }
        data
    }

    fn paint(
        data: &mut [u8],
        stride: usize,
        rows: std::ops::Range<usize>,
        xs: std::ops::Range<usize>,
        rgb: [u8; 3],
    ) {
        for row in rows {
            for x in xs.clone() {
                let at = row * stride + x * 4;
                data[at..at + 4].copy_from_slice(&[rgb[0], rgb[1], rgb[2], 255]);
            }
        }
    }

    fn three_sheets() -> Vec<u8> {
        let stride = W * 4;
        let mut data = canvas(stride);
        for (top, bottom) in [(5, 20), (25, 40), (45, 58)] {
            paint(&mut data, stride, top..bottom, 2..18, SHEET);
        }
        paint(&mut data, stride, 8..10, 4..10, INK);
        paint(&mut data, stride, 30..33, 4..10, INK);
        data
    }

    fn view(data: &[u8]) -> Rgba<'_> {
        Rgba {
            data,
            width: W,
            height: H,
            stride: W * 4,
        }
    }

    #[test]
    fn three_sheets_report_exact_rows() {
        let data = three_sheets();
        let seen = observe(&view(&data), SHEET, DESK, INK).unwrap();
        assert_eq!(seen.len(), 3);
        assert_eq!(
            seen[0],
            ObservedChapter {
                sheet_top: 5,
                sheet_bottom: 20,
                first_ink: 8,
                last_ink: 10
            }
        );
        assert_eq!(
            seen[1],
            ObservedChapter {
                sheet_top: 25,
                sheet_bottom: 40,
                first_ink: 30,
                last_ink: 33
            }
        );
    }

    #[test]
    fn sheet_without_ink_reports_an_empty_ink_range_at_its_top() {
        let data = three_sheets();
        let seen = observe(&view(&data), SHEET, DESK, INK).unwrap();
        assert_eq!(
            seen[2],
            ObservedChapter {
                sheet_top: 45,
                sheet_bottom: 58,
                first_ink: 45,
                last_ink: 45
            }
        );
    }

    #[test]
    fn buffer_without_sheet_colour_has_no_sheet() {
        let data = canvas(W * 4);
        assert_eq!(
            observe(&view(&data), SHEET, DESK, INK),
            Err(OracleError::NoSheetFound)
        );
    }

    #[test]
    fn ink_between_sheets_is_reported_with_its_row() {
        let mut data = three_sheets();
        paint(&mut data, W * 4, 22..23, 4..8, INK);
        assert_eq!(
            observe(&view(&data), SHEET, DESK, INK),
            Err(OracleError::InkOutsideSheet { row: 22 })
        );
    }

    #[test]
    fn short_buffer_or_small_stride_is_uneven() {
        let data = three_sheets();
        let short = Rgba {
            data: &data[..data.len() - 1],
            width: W,
            height: H,
            stride: W * 4,
        };
        assert_eq!(
            observe(&short, SHEET, DESK, INK),
            Err(OracleError::UnevenBuffer)
        );
        let narrow = Rgba {
            data: &data,
            width: W,
            height: H,
            stride: W * 4 - 1,
        };
        assert_eq!(
            observe(&narrow, SHEET, DESK, INK),
            Err(OracleError::UnevenBuffer)
        );
    }

    #[test]
    fn padded_stride_is_honoured() {
        let stride = W * 4 + 8;
        let mut data = canvas(stride);
        paint(&mut data, stride, 5..20, 2..18, SHEET);
        paint(&mut data, stride, 8..10, 4..10, INK);
        let image = Rgba {
            data: &data,
            width: W,
            height: H,
            stride,
        };
        let seen = observe(&image, SHEET, DESK, INK).unwrap();
        assert_eq!(
            seen,
            vec![ObservedChapter {
                sheet_top: 5,
                sheet_bottom: 20,
                first_ink: 8,
                last_ink: 10
            }]
        );
    }

    #[test]
    fn an_edge_two_pixels_off_is_reported_as_two() {
        let stride = W * 4;
        let mut data = canvas(stride);
        paint(&mut data, stride, 7..20, 2..18, SHEET);
        let seen = observe(&view(&data), SHEET, DESK, INK).unwrap();
        let expected_top = 5usize;
        assert_eq!(seen[0].sheet_top.abs_diff(expected_top), 2);
    }
}

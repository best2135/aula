use std::time::Duration;

use aula_proto::wired::REPORT_ID;
use aula_proto::wired::{REPORT_LEN, WIRED_PAGE_LEN, WiredCommand, WiredReport, encode_pages};
use aula_proto::{
    COLOR_TABLE_LEN, ColorTable, Frame, Keymap, LED_BLOCK_LEN, Layer, LedBlock, MACRO_BLOCK_SIZE,
    MACRO_BUFFER_SIZE, MATRIX_ENTRIES, MATRIX_LEN, Model, RGB_TABLE_LEN, Rgb, RgbTable,
};

use crate::connection::Connection;
use crate::error::Error;

/// Delay before each 512-byte write chunk (`docs/protocol/wired.md`).
pub(crate) const WIRED_CHUNK_DELAY: Duration = Duration::from_millis(20);
/// Delay between resending after a failed `SetFeature`.
pub(crate) const WIRED_RETRY_DELAY: Duration = Duration::from_millis(70);
/// Maximum number of sends of the same report before giving up.
pub(crate) const WIRED_RETRIES: usize = 3;
/// Wait after a read request before getting the reply feature report.
pub(crate) const WIRED_READ_WAIT: Duration = Duration::from_millis(20);

/// Pages in the wired macro buffer: 4096 bytes in 512-byte pages.
const MACRO_PAGES: u8 = (MACRO_BUFFER_SIZE / MACRO_BLOCK_SIZE) as u8;

/// Feature-report I/O the wired runners drive.
///
/// [`Connection`] implements it over the hidraw node; tests implement
/// it with an in-memory mock whose `sleep` records instead of waiting.
pub(crate) trait FeatureIo {
    fn send_report(&self, report: &WiredReport) -> Result<(), Error>;
    fn recv_report(&self) -> Result<WiredReport, Error>;
    fn sleep(&self, dur: Duration);
}

impl FeatureIo for Connection {
    fn send_report(&self, report: &WiredReport) -> Result<(), Error> {
        self.send_wired_report(report)
    }

    fn recv_report(&self) -> Result<WiredReport, Error> {
        self.recv_wired_report()
    }

    fn sleep(&self, dur: Duration) {
        std::thread::sleep(dur);
    }
}

/// Sends `report`, resending on I/O errors up to [`WIRED_RETRIES`]
/// sends in total, waiting [`WIRED_RETRY_DELAY`] between sends.
/// Non-I/O errors are returned immediately.
fn send_with_retries<T: FeatureIo>(io: &T, report: &WiredReport) -> Result<(), Error> {
    let mut failed = 0usize;
    loop {
        match io.send_report(report) {
            Ok(()) => return Ok(()),
            Err(Error::Io(err)) => {
                failed += 1;
                if failed >= WIRED_RETRIES {
                    return Err(Error::Io(err));
                }
                io.sleep(WIRED_RETRY_DELAY);
            }
            Err(err) => return Err(err),
        }
    }
}

/// Builds a read-request report: header
/// `[0x06, cmd, sub, 0, total, index, chunk_len_lo, chunk_len_hi]`
/// with a zero payload.
fn read_request(
    cmd: WiredCommand,
    sub: u8,
    total: u8,
    index: u8,
    chunk_len: usize,
) -> Result<WiredReport, Error> {
    if chunk_len > WIRED_PAGE_LEN {
        return Err(Error::Protocol(format!(
            "wired chunk length {chunk_len} exceeds one page ({WIRED_PAGE_LEN} bytes)"
        )));
    }
    let len = u16::try_from(chunk_len)
        .map_err(|err| Error::Protocol(format!("wired chunk length {chunk_len}: {err}")))?;
    let mut bytes = [0u8; REPORT_LEN];
    bytes[0] = REPORT_ID;
    bytes[1] = cmd.byte();
    bytes[2] = sub;
    bytes[4] = total;
    bytes[5] = index;
    bytes[6..8].copy_from_slice(&len.to_le_bytes());
    WiredReport::from_bytes(&bytes)
        .map_err(|err| Error::Protocol(format!("invalid wired read request: {err:?}")))
}

/// Reads one page: sends the request for page `index` of `total`,
/// waits [`WIRED_READ_WAIT`], reads the reply and returns its payload
/// truncated to `chunk_len`. The reply command, index and total are
/// not verified, matching the OEM reader (`docs/protocol/wired.md`).
fn read_page_with<T: FeatureIo>(
    io: &T,
    cmd: WiredCommand,
    sub: u8,
    total: u8,
    index: u8,
    chunk_len: usize,
) -> Result<Vec<u8>, Error> {
    let request = read_request(cmd, sub, total, index, chunk_len)?;
    send_with_retries(io, &request)?;
    io.sleep(WIRED_READ_WAIT);
    let reply = io.recv_report()?;
    let payload = reply.payload();
    Ok(payload[..payload.len().min(chunk_len)].to_vec())
}

/// Reads `pages` pages under `cmd`/`sub`, each requesting `chunk_len`
/// payload bytes, and concatenates the replies in page order.
pub(crate) fn wired_read_pages_with<T: FeatureIo>(
    io: &T,
    cmd: WiredCommand,
    sub: u8,
    pages: u8,
    chunk_len: usize,
) -> Result<Vec<u8>, Error> {
    if pages == 0 {
        return Err(Error::Protocol(
            "wired read needs at least one page".to_string(),
        ));
    }
    let mut data = Vec::with_capacity(usize::from(pages) * chunk_len);
    for index in 0..pages {
        data.extend(read_page_with(io, cmd, sub, pages, index, chunk_len)?);
    }
    Ok(data)
}

/// Writes `data` under `cmd`/`sub`, chunked into 512-byte pages by
/// [`encode_pages`], waiting [`WIRED_CHUNK_DELAY`] before each page.
pub(crate) fn wired_write_pages_with<T: FeatureIo>(
    io: &T,
    cmd: WiredCommand,
    sub: u8,
    data: &[u8],
) -> Result<(), Error> {
    for page in encode_pages(cmd, sub, data) {
        io.sleep(WIRED_CHUNK_DELAY);
        send_with_retries(io, &page)?;
    }
    Ok(())
}

/// Reads the model ID (`0x82` GetPsd): the reply payload is the
/// 6-byte product signature, whose last byte is the model ID.
pub(crate) fn read_model_with<T: FeatureIo>(io: &T) -> Result<Model, Error> {
    let bytes = wired_read_pages_with(io, WiredCommand::GetPsd, 1, 1, 6)?;
    let model = *bytes
        .get(5)
        .ok_or_else(|| Error::Protocol(format!("short Psd reply: {} bytes", bytes.len())))?;
    Ok(Model::from_id(model))
}

/// Reads and parses the 128-byte LED settings block (`0x84` GetLed).
pub(crate) fn read_led_block_with<T: FeatureIo>(io: &T) -> Result<LedBlock, Error> {
    let bytes = wired_read_pages_with(io, WiredCommand::GetLed, 0, 1, LED_BLOCK_LEN)?;
    LedBlock::parse(&bytes)
        .map_err(|err| Error::Protocol(format!("invalid LED settings block: {err:?}")))
}

/// Reads and parses one keymap layer (`0x83` GetMatrix, sub = layer).
pub(crate) fn read_keymap_with<T: FeatureIo>(io: &T, layer: Layer) -> Result<Keymap, Error> {
    let bytes = wired_read_pages_with(io, WiredCommand::GetMatrix, layer.sub(), 1, MATRIX_LEN)?;
    Keymap::parse(&bytes)
        .map_err(|err| Error::Protocol(format!("invalid keymap layer bytes: {err:?}")))
}

/// Reads and parses one per-key color table group (`0x86` GetGame;
/// on wired, `0x06`/`0x86` are the per-key colors, not a reset).
pub(crate) fn read_color_table_with<T: FeatureIo>(io: &T, group: u8) -> Result<ColorTable, Error> {
    let bytes = wired_read_pages_with(io, WiredCommand::GetGame, group, 1, COLOR_TABLE_LEN)?;
    ColorTable::parse(&bytes)
        .map_err(|err| Error::Protocol(format!("invalid color table bytes: {err:?}")))
}

/// Reads and parses the RGB palette table (`0x8A` GetRgbTable).
pub(crate) fn read_rgb_table_with<T: FeatureIo>(io: &T) -> Result<RgbTable, Error> {
    let bytes = wired_read_pages_with(io, WiredCommand::GetRgbTable, 0, 1, RGB_TABLE_LEN)?;
    RgbTable::parse(&bytes)
        .map_err(|err| Error::Protocol(format!("invalid RGB table bytes: {err:?}")))
}

/// Reads one 512-byte macro page (`0x85` GetMacro): the request names
/// the page index out of the 8-page buffer, as confirmed on a wired
/// F75 (`research/f75-wired-readback.md`).
pub(crate) fn read_macro_block_with<T: FeatureIo>(
    io: &T,
    block_index: u8,
) -> Result<Vec<u8>, Error> {
    let pages = MACRO_PAGES;
    if block_index >= pages {
        return Err(Error::Protocol(format!(
            "macro block index {block_index} out of range (0..{pages})"
        )));
    }
    read_page_with(
        io,
        WiredCommand::GetMacro,
        0,
        pages,
        block_index,
        MACRO_BLOCK_SIZE,
    )
}

/// Reads the whole macro buffer: 8 pages of 512 bytes (`0x85`).
pub(crate) fn read_macro_buffer_with<T: FeatureIo>(io: &T) -> Result<Vec<u8>, Error> {
    wired_read_pages_with(io, WiredCommand::GetMacro, 0, MACRO_PAGES, MACRO_BLOCK_SIZE)
}

/// Writes the 128-byte LED settings block (`0x04` SetLed).
pub(crate) fn write_led_block_with<T: FeatureIo>(io: &T, block: &LedBlock) -> Result<(), Error> {
    wired_write_pages_with(io, WiredCommand::SetLed, 0, &block.encode())
}

/// Writes one keymap layer (`0x03` SetMatrix, sub = layer).
pub(crate) fn write_keymap_with<T: FeatureIo>(
    io: &T,
    layer: Layer,
    keymap: &Keymap,
) -> Result<(), Error> {
    wired_write_pages_with(io, WiredCommand::SetMatrix, layer.sub(), &keymap.encode())
}

/// Writes one per-key color table group (`0x06` SetGame, sub = group).
pub(crate) fn write_color_table_with<T: FeatureIo>(
    io: &T,
    group: u8,
    colors: &ColorTable,
) -> Result<(), Error> {
    wired_write_pages_with(io, WiredCommand::SetGame, group, &colors.encode())
}

/// Writes the RGB palette table (`0x0A` SetRgbTable).
pub(crate) fn write_rgb_table_with<T: FeatureIo>(io: &T, table: &RgbTable) -> Result<(), Error> {
    wired_write_pages_with(io, WiredCommand::SetRgbTable, 0, &table.encode())
}

/// Writes the whole macro buffer (`0x05` SetMacro), rejecting
/// buffers over [`MACRO_BUFFER_SIZE`] before anything is sent.
pub(crate) fn write_macro_buffer_with<T: FeatureIo>(io: &T, buffer: &[u8]) -> Result<(), Error> {
    if buffer.len() > MACRO_BUFFER_SIZE {
        return Err(Error::Protocol(format!(
            "macro buffer too large: {} bytes (max {MACRO_BUFFER_SIZE})",
            buffer.len()
        )));
    }
    wired_write_pages_with(io, WiredCommand::SetMacro, 0, buffer)
}

/// Sends one direct-mode frame (`0x08` SetRealData): the frame's
/// first [`MATRIX_ENTRIES`] LED slots, missing entries as black.
pub(crate) fn send_direct_frame_with<T: FeatureIo>(io: &T, frame: &Frame) -> Result<(), Error> {
    let mut leds = [Rgb::default(); MATRIX_ENTRIES];
    for (i, slot) in leds.iter_mut().enumerate() {
        *slot = u8::try_from(i)
            .ok()
            .and_then(|led| frame.get(led))
            .unwrap_or_default();
    }
    let report = aula_proto::wired::direct_frame(&leds);
    send_with_retries(io, &report)
}

#[cfg(test)]
#[path = "wired_tests.rs"]
mod tests;

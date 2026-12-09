/// Returns every HID usage page declared by a report descriptor.
///
/// Parses short items (and skips long items), collecting the value of each
/// global Usage Page item (tag 0). Truncated trailing items are ignored.
pub fn usage_pages(descriptor: &[u8]) -> Vec<u16> {
    let mut pages = Vec::new();
    let mut i = 0;
    while i < descriptor.len() {
        let prefix = descriptor[i];
        i += 1;
        if prefix == 0xFE {
            // Long item: one count byte, one tag byte, then count data bytes.
            if i + 1 >= descriptor.len() {
                break;
            }
            let count = descriptor[i] as usize;
            i = (i + 2).saturating_add(count).min(descriptor.len());
            continue;
        }
        let size = match prefix & 0x03 {
            0 => 0,
            1 => 1,
            2 => 2,
            _ => 4,
        };
        let item_type = (prefix >> 2) & 0x03;
        let tag = (prefix >> 4) & 0x0f;
        if i + size > descriptor.len() {
            break;
        }
        if item_type == 1 && tag == 0 {
            let mut value: u32 = 0;
            for (n, b) in descriptor[i..i + size].iter().enumerate() {
                value |= u32::from(*b) << (8 * n);
            }
            pages.push(value as u16);
        }
        i += size;
    }
    pages
}

#[cfg(test)]
#[path = "descriptor_tests.rs"]
mod tests;

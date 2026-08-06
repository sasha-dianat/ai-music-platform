use std::collections::BTreeSet;

use amp_types::{ContractError, ErrorCode};

const LOCAL_HEADER: u32 = 0x0403_4b50;
const CENTRAL_HEADER: u32 = 0x0201_4b50;
const END_OF_CENTRAL_DIRECTORY: u32 = 0x0605_4b50;
const UTF8_FLAG: u16 = 0x0800;
const STORE_METHOD: u16 = 0;
const DOS_DATE_1980_01_01: u16 = 0x0021;
const MAX_ENTRY_COUNT: usize = 1_024;
const MAX_ENTRY_BYTES: usize = 64 * 1_024 * 1_024;
const MAX_TOTAL_BYTES: usize = 256 * 1_024 * 1_024;

#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) struct ZipEntry {
    pub name: String,
    pub bytes: Vec<u8>,
}

pub(crate) fn write_store(entries: &[ZipEntry]) -> Result<Vec<u8>, ContractError> {
    validate_entries(entries)?;
    let mut output = Vec::new();
    let mut central = Vec::new();
    for entry in entries {
        let name = entry.name.as_bytes();
        let crc = crc32(&entry.bytes);
        let size = u32::try_from(entry.bytes.len()).map_err(|_| overflow("zip.entry.size"))?;
        let name_len = u16::try_from(name.len()).map_err(|_| overflow("zip.entry.name"))?;
        let local_offset = u32::try_from(output.len()).map_err(|_| overflow("zip.offset"))?;

        push_u32(&mut output, LOCAL_HEADER);
        push_u16(&mut output, 20);
        push_u16(&mut output, UTF8_FLAG);
        push_u16(&mut output, STORE_METHOD);
        push_u16(&mut output, 0);
        push_u16(&mut output, DOS_DATE_1980_01_01);
        push_u32(&mut output, crc);
        push_u32(&mut output, size);
        push_u32(&mut output, size);
        push_u16(&mut output, name_len);
        push_u16(&mut output, 0);
        output.extend_from_slice(name);
        output.extend_from_slice(&entry.bytes);

        push_u32(&mut central, CENTRAL_HEADER);
        push_u16(&mut central, 20);
        push_u16(&mut central, 20);
        push_u16(&mut central, UTF8_FLAG);
        push_u16(&mut central, STORE_METHOD);
        push_u16(&mut central, 0);
        push_u16(&mut central, DOS_DATE_1980_01_01);
        push_u32(&mut central, crc);
        push_u32(&mut central, size);
        push_u32(&mut central, size);
        push_u16(&mut central, name_len);
        push_u16(&mut central, 0);
        push_u16(&mut central, 0);
        push_u16(&mut central, 0);
        push_u16(&mut central, 0);
        push_u32(&mut central, 0);
        push_u32(&mut central, local_offset);
        central.extend_from_slice(name);
    }
    let central_offset = u32::try_from(output.len()).map_err(|_| overflow("zip.central.offset"))?;
    let central_size = u32::try_from(central.len()).map_err(|_| overflow("zip.central.size"))?;
    output.extend_from_slice(&central);
    let entry_count = u16::try_from(entries.len()).map_err(|_| overflow("zip.entry_count"))?;
    push_u32(&mut output, END_OF_CENTRAL_DIRECTORY);
    push_u16(&mut output, 0);
    push_u16(&mut output, 0);
    push_u16(&mut output, entry_count);
    push_u16(&mut output, entry_count);
    push_u32(&mut output, central_size);
    push_u32(&mut output, central_offset);
    push_u16(&mut output, 0);
    if output.len() > MAX_TOTAL_BYTES {
        return Err(overflow("zip.total_bytes"));
    }
    Ok(output)
}

pub(crate) fn read_store(bytes: &[u8]) -> Result<Vec<ZipEntry>, ContractError> {
    if bytes.len() < 22 || bytes.len() > MAX_TOTAL_BYTES {
        return Err(invalid("zip.length"));
    }
    let eocd = bytes.len() - 22;
    if le_u32(bytes, eocd)? != END_OF_CENTRAL_DIRECTORY
        || le_u16(bytes, eocd + 4)? != 0
        || le_u16(bytes, eocd + 6)? != 0
        || le_u16(bytes, eocd + 20)? != 0
    {
        return Err(invalid("zip.eocd"));
    }
    let disk_entries = usize::from(le_u16(bytes, eocd + 8)?);
    let entry_count = usize::from(le_u16(bytes, eocd + 10)?);
    let central_size =
        usize::try_from(le_u32(bytes, eocd + 12)?).map_err(|_| overflow("zip.central.size"))?;
    let central_offset =
        usize::try_from(le_u32(bytes, eocd + 16)?).map_err(|_| overflow("zip.central.offset"))?;
    if disk_entries != entry_count
        || entry_count == 0
        || entry_count > MAX_ENTRY_COUNT
        || central_offset.checked_add(central_size) != Some(eocd)
    {
        return Err(invalid("zip.central.directory"));
    }

    let mut cursor = central_offset;
    let mut entries = Vec::with_capacity(entry_count);
    let mut expected_local_offset = 0_usize;
    for _ in 0..entry_count {
        let central_end = cursor
            .checked_add(46)
            .ok_or_else(|| overflow("zip.central.header"))?;
        if central_end > eocd || le_u32(bytes, cursor)? != CENTRAL_HEADER {
            return Err(invalid("zip.central.header"));
        }
        let flags = le_u16(bytes, cursor + 8)?;
        let method = le_u16(bytes, cursor + 10)?;
        let crc = le_u32(bytes, cursor + 16)?;
        let compressed =
            usize::try_from(le_u32(bytes, cursor + 20)?).map_err(|_| overflow("zip.entry.size"))?;
        let uncompressed =
            usize::try_from(le_u32(bytes, cursor + 24)?).map_err(|_| overflow("zip.entry.size"))?;
        let name_len = usize::from(le_u16(bytes, cursor + 28)?);
        let extra_len = usize::from(le_u16(bytes, cursor + 30)?);
        let comment_len = usize::from(le_u16(bytes, cursor + 32)?);
        let disk = le_u16(bytes, cursor + 34)?;
        let local_offset = usize::try_from(le_u32(bytes, cursor + 42)?)
            .map_err(|_| overflow("zip.local.offset"))?;
        let name_end = central_end
            .checked_add(name_len)
            .ok_or_else(|| overflow("zip.entry.name"))?;
        if flags != UTF8_FLAG
            || method != STORE_METHOD
            || compressed != uncompressed
            || uncompressed > MAX_ENTRY_BYTES
            || extra_len != 0
            || comment_len != 0
            || disk != 0
            || name_end > eocd
            || local_offset != expected_local_offset
        {
            return Err(invalid("zip.central.entry"));
        }
        let name = std::str::from_utf8(&bytes[central_end..name_end])
            .map_err(|_| invalid("zip.entry.name"))?
            .to_owned();
        validate_name(&name)?;
        let (local_name, data, local_end) = read_local(bytes, local_offset, uncompressed, crc)?;
        if local_name != name || local_end > central_offset {
            return Err(invalid("zip.local.mismatch"));
        }
        expected_local_offset = local_end;
        entries.push(ZipEntry {
            name,
            bytes: data.to_vec(),
        });
        cursor = name_end;
    }
    if cursor != eocd || expected_local_offset != central_offset {
        return Err(invalid("zip.directory.bounds"));
    }
    validate_entries(&entries)?;
    Ok(entries)
}

fn read_local(
    bytes: &[u8],
    offset: usize,
    expected_size: usize,
    expected_crc: u32,
) -> Result<(String, &[u8], usize), ContractError> {
    let header_end = offset
        .checked_add(30)
        .ok_or_else(|| overflow("zip.local.header"))?;
    if header_end > bytes.len()
        || le_u32(bytes, offset)? != LOCAL_HEADER
        || le_u16(bytes, offset + 6)? != UTF8_FLAG
        || le_u16(bytes, offset + 8)? != STORE_METHOD
        || le_u32(bytes, offset + 14)? != expected_crc
        || usize::try_from(le_u32(bytes, offset + 18)?) != Ok(expected_size)
        || usize::try_from(le_u32(bytes, offset + 22)?) != Ok(expected_size)
        || le_u16(bytes, offset + 28)? != 0
    {
        return Err(invalid("zip.local.header"));
    }
    let name_len = usize::from(le_u16(bytes, offset + 26)?);
    let name_end = header_end
        .checked_add(name_len)
        .ok_or_else(|| overflow("zip.local.name"))?;
    let data_end = name_end
        .checked_add(expected_size)
        .ok_or_else(|| overflow("zip.local.data"))?;
    let name = std::str::from_utf8(
        bytes
            .get(header_end..name_end)
            .ok_or_else(|| invalid("zip.local.name"))?,
    )
    .map_err(|_| invalid("zip.local.name"))?
    .to_owned();
    let data = bytes
        .get(name_end..data_end)
        .ok_or_else(|| invalid("zip.local.data"))?;
    if crc32(data) != expected_crc {
        return Err(ContractError::new(
            ErrorCode::IntegrityFailure,
            "zip.entry.crc32",
            false,
        ));
    }
    Ok((name, data, data_end))
}

fn validate_entries(entries: &[ZipEntry]) -> Result<(), ContractError> {
    if entries.is_empty() || entries.len() > MAX_ENTRY_COUNT {
        return Err(invalid("zip.entry_count"));
    }
    let mut names = BTreeSet::new();
    let mut folded_names = BTreeSet::new();
    let mut total = 0_usize;
    for entry in entries {
        validate_name(&entry.name)?;
        total = total
            .checked_add(entry.bytes.len())
            .ok_or_else(|| overflow("zip.total_bytes"))?;
        if entry.bytes.len() > MAX_ENTRY_BYTES
            || total > MAX_TOTAL_BYTES
            || !names.insert(entry.name.clone())
            || !folded_names.insert(entry.name.to_lowercase())
        {
            return Err(invalid("zip.entry"));
        }
    }
    if entries.windows(2).any(|pair| pair[0].name >= pair[1].name) {
        return Err(invalid("zip.entry.order"));
    }
    Ok(())
}

fn validate_name(name: &str) -> Result<(), ContractError> {
    if name.is_empty()
        || name.len() > 1_024
        || name.starts_with('/')
        || name.ends_with('/')
        || name.contains('\\')
        || name.contains(':')
        || name
            .split('/')
            .any(|part| part.is_empty() || part == "." || part == "..")
    {
        return Err(invalid("zip.entry.name"));
    }
    Ok(())
}

fn crc32(bytes: &[u8]) -> u32 {
    let mut crc = u32::MAX;
    for byte in bytes {
        crc ^= u32::from(*byte);
        for _ in 0..8 {
            crc = (crc >> 1) ^ (0xedb8_8320 & (0_u32.wrapping_sub(crc & 1)));
        }
    }
    !crc
}

fn push_u16(output: &mut Vec<u8>, value: u16) {
    output.extend_from_slice(&value.to_le_bytes());
}

fn push_u32(output: &mut Vec<u8>, value: u32) {
    output.extend_from_slice(&value.to_le_bytes());
}

fn le_u16(bytes: &[u8], offset: usize) -> Result<u16, ContractError> {
    let end = offset.checked_add(2).ok_or_else(|| overflow("zip.u16"))?;
    Ok(u16::from_le_bytes(
        bytes
            .get(offset..end)
            .ok_or_else(|| invalid("zip.u16"))?
            .try_into()
            .map_err(|_| invalid("zip.u16"))?,
    ))
}

fn le_u32(bytes: &[u8], offset: usize) -> Result<u32, ContractError> {
    let end = offset.checked_add(4).ok_or_else(|| overflow("zip.u32"))?;
    Ok(u32::from_le_bytes(
        bytes
            .get(offset..end)
            .ok_or_else(|| invalid("zip.u32"))?
            .try_into()
            .map_err(|_| invalid("zip.u32"))?,
    ))
}

fn invalid(path: &'static str) -> ContractError {
    ContractError::new(ErrorCode::InvalidSchema, path, false)
}

fn overflow(path: &'static str) -> ContractError {
    ContractError::new(ErrorCode::NumericOverflow, path, false)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn store_archive_round_trips_and_rejects_corruption_and_unsafe_names() {
        let entries = vec![
            ZipEntry {
                name: "metadata.xml".to_owned(),
                bytes: b"<MetaData/>".to_vec(),
            },
            ZipEntry {
                name: "project.xml".to_owned(),
                bytes: b"<Project/>".to_vec(),
            },
        ];
        let archive = write_store(&entries).expect("write archive");
        assert_eq!(read_store(&archive).expect("read archive"), entries);
        let mut corrupt = archive;
        let payload = corrupt
            .windows(b"<MetaData/>".len())
            .position(|window| window == b"<MetaData/>")
            .expect("payload");
        corrupt[payload] ^= 1;
        assert!(read_store(&corrupt).is_err());
        assert!(
            write_store(&[ZipEntry {
                name: "../project.xml".to_owned(),
                bytes: Vec::new(),
            }])
            .is_err()
        );
        assert!(
            write_store(&[
                ZipEntry {
                    name: "Project.xml".to_owned(),
                    bytes: Vec::new(),
                },
                ZipEntry {
                    name: "project.xml".to_owned(),
                    bytes: Vec::new(),
                },
            ])
            .is_err()
        );
        assert!(
            write_store(&[ZipEntry {
                name: "/absolute.xml".to_owned(),
                bytes: Vec::new(),
            }])
            .is_err()
        );

        let mut trailing = write_store(&entries).expect("write archive");
        trailing.push(0);
        assert!(read_store(&trailing).is_err());

        let mut compressed = write_store(&entries).expect("write archive");
        compressed[8..10].copy_from_slice(&8_u16.to_le_bytes());
        assert!(read_store(&compressed).is_err());
    }
}

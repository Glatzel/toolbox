use std::fs::File;
use std::io::Read;
use std::path::{Path, PathBuf};

use axum::body::Body;
use axum::http::{StatusCode, header};
use axum::response::{IntoResponse, Response};
use bytes::{BufMut, Bytes, BytesMut};
use futures::stream;
use percent_encoding::{AsciiSet, CONTROLS, utf8_percent_encode};
use tokio::sync::mpsc;
use walkdir::WalkDir;

use crate::server::files::is_hidden;

const CHUNK_SIZE: usize = 64 * 1024;
const FLAG_DATA_DESCRIPTOR_UTF8: u16 = 0x0808;
const METHOD_STORE: u16 = 0;

const RFC5987_ENCODE_SET: &AsciiSet = &CONTROLS
    .add(b' ')
    .add(b'"')
    .add(b'%')
    .add(b'\'')
    .add(b'(')
    .add(b')')
    .add(b'*')
    .add(b',')
    .add(b'/')
    .add(b':')
    .add(b';')
    .add(b'<')
    .add(b'=')
    .add(b'>')
    .add(b'?')
    .add(b'@')
    .add(b'[')
    .add(b'\\')
    .add(b']')
    .add(b'{')
    .add(b'}');

const fn make_crc32_table() -> [u32; 256] {
    let mut table = [0_u32; 256];
    let mut i = 0;
    while i < 256 {
        let mut crc = i as u32;
        let mut j = 0;
        while j < 8 {
            if crc & 1 != 0 {
                crc = (crc >> 1) ^ 0xEDB8_8320;
            } else {
                crc >>= 1;
            }
            j += 1;
        }
        table[i] = crc;
        i += 1;
    }
    table
}

const CRC32_TABLE: [u32; 256] = make_crc32_table();

fn crc32_update(crc: u32, data: &[u8]) -> u32 {
    let mut c = !crc;
    for &b in data {
        let idx = ((c ^ u32::from(b)) & 0xFF) as usize;
        c = (c >> 8) ^ CRC32_TABLE[idx];
    }
    !c
}

struct CentralRecord {
    name: Vec<u8>,
    crc32: u32,
    size: u64,
    local_header_offset: u64,
    is_dir: bool,
}

struct ZipStreamWriter {
    tx: mpsc::Sender<Result<Bytes, std::io::Error>>,
    offset: u64,
    records: Vec<CentralRecord>,
}

impl ZipStreamWriter {
    fn new(tx: mpsc::Sender<Result<Bytes, std::io::Error>>) -> Self {
        Self {
            tx,
            offset: 0,
            records: Vec::new(),
        }
    }

    fn send_bytes(&mut self, bytes: Bytes) -> bool {
        let len = bytes.len() as u64;
        if self.tx.blocking_send(Ok(bytes)).is_err() {
            return false;
        }
        self.offset += len;
        true
    }

    fn write_dir_entry(&mut self, archive_path: &str) -> bool {
        let mut normalized = archive_path.trim_matches('/').to_owned();
        if normalized.is_empty() {
            return true;
        }
        normalized.push('/');
        let name = normalized.into_bytes();
        let local_offset = self.offset;

        let mut hdr = BytesMut::with_capacity(30 + name.len());
        hdr.put_u32_le(0x0403_4b50);
        hdr.put_u16_le(20);
        hdr.put_u16_le(0x0800); // UTF-8, no data descriptor needed for empty dir
        hdr.put_u16_le(METHOD_STORE);
        hdr.put_u16_le(0);
        hdr.put_u16_le(0x5421);
        hdr.put_u32_le(0);
        hdr.put_u32_le(0);
        hdr.put_u32_le(0);
        hdr.put_u16_le(name.len().min(u16::MAX as usize) as u16);
        hdr.put_u16_le(0);
        hdr.put_slice(&name[..name.len().min(u16::MAX as usize)]);

        if !self.send_bytes(hdr.freeze()) {
            return false;
        }

        self.records.push(CentralRecord {
            name,
            crc32: 0,
            size: 0,
            local_header_offset: local_offset,
            is_dir: true,
        });
        true
    }

    fn write_file_entry(&mut self, archive_path: &str, disk_path: &Path) -> bool {
        let normalized = archive_path.trim_matches('/');
        if normalized.is_empty() {
            return true;
        }
        let mut file = match File::open(disk_path) {
            Ok(f) => f,
            Err(_) => return true, // skip unreadable file
        };

        let name = normalized.as_bytes().to_vec();
        let name_len = name.len().min(u16::MAX as usize);
        let local_offset = self.offset;

        let mut hdr = BytesMut::with_capacity(30 + name_len);
        hdr.put_u32_le(0x0403_4b50);
        hdr.put_u16_le(45); // ZIP64-capable reader version
        hdr.put_u16_le(FLAG_DATA_DESCRIPTOR_UTF8);
        hdr.put_u16_le(METHOD_STORE);
        hdr.put_u16_le(0);
        hdr.put_u16_le(0x5421);
        hdr.put_u32_le(0); // crc in data descriptor
        hdr.put_u32_le(0); // compressed size in data descriptor
        hdr.put_u32_le(0); // uncompressed size in data descriptor
        hdr.put_u16_le(name_len as u16);
        hdr.put_u16_le(0);
        hdr.put_slice(&name[..name_len]);

        if !self.send_bytes(hdr.freeze()) {
            return false;
        }

        let mut crc = 0_u32;
        let mut size = 0_u64;
        let mut buf = vec![0_u8; CHUNK_SIZE];
        loop {
            match file.read(&mut buf) {
                Ok(0) => break,
                Ok(n) => {
                    crc = crc32_update(crc, &buf[..n]);
                    size += n as u64;
                    if !self.send_bytes(Bytes::copy_from_slice(&buf[..n])) {
                        return false;
                    }
                }
                Err(e) => {
                    let _ = self.tx.blocking_send(Err(e));
                    return false;
                }
            }
        }

        // Write Data Descriptor (ZIP64 if size >= u32::MAX, else standard)
        if size >= u64::from(u32::MAX) {
            let mut dd = BytesMut::with_capacity(24);
            dd.put_u32_le(0x0807_4b50);
            dd.put_u32_le(crc);
            dd.put_u64_le(size);
            dd.put_u64_le(size);
            if !self.send_bytes(dd.freeze()) {
                return false;
            }
        } else {
            let mut dd = BytesMut::with_capacity(16);
            dd.put_u32_le(0x0807_4b50);
            dd.put_u32_le(crc);
            dd.put_u32_le(size as u32);
            dd.put_u32_le(size as u32);
            if !self.send_bytes(dd.freeze()) {
                return false;
            }
        }

        self.records.push(CentralRecord {
            name: name[..name_len].to_vec(),
            crc32: crc,
            size,
            local_header_offset: local_offset,
            is_dir: false,
        });
        true
    }

    fn finish(mut self) {
        let cd_offset = self.offset;
        let mut cd_buf = BytesMut::new();
        let records = std::mem::take(&mut self.records);
        let mut need_zip64 = cd_offset >= u64::from(u32::MAX) || records.len() >= u16::MAX as usize;

        for rec in &records {
            let need_rec_z64 =
                rec.size >= u64::from(u32::MAX) || rec.local_header_offset >= u64::from(u32::MAX);
            if need_rec_z64 {
                need_zip64 = true;
            }

            let extra_len: u16 = if need_rec_z64 { 28 } else { 0 };
            cd_buf.put_u32_le(0x0201_4b50);
            cd_buf.put_u16_le((3 << 8) | 45); // Unix + version 4.5
            cd_buf.put_u16_le(if rec.is_dir { 20 } else { 45 });
            cd_buf.put_u16_le(if rec.is_dir {
                0x0800
            } else {
                FLAG_DATA_DESCRIPTOR_UTF8
            });
            cd_buf.put_u16_le(METHOD_STORE);
            cd_buf.put_u16_le(0);
            cd_buf.put_u16_le(0x5421);
            cd_buf.put_u32_le(rec.crc32);
            cd_buf.put_u32_le(if rec.size >= u64::from(u32::MAX) {
                u32::MAX
            } else {
                rec.size as u32
            });
            cd_buf.put_u32_le(if rec.size >= u64::from(u32::MAX) {
                u32::MAX
            } else {
                rec.size as u32
            });
            cd_buf.put_u16_le(rec.name.len() as u16);
            cd_buf.put_u16_le(extra_len);
            cd_buf.put_u16_le(0); // comment len
            cd_buf.put_u16_le(0); // disk start
            cd_buf.put_u16_le(0); // internal attrs
            let ext_attr: u32 = if rec.is_dir {
                (0o040755_u32 << 16) | 0x10
            } else {
                0o100644_u32 << 16
            };
            cd_buf.put_u32_le(ext_attr);
            cd_buf.put_u32_le(if rec.local_header_offset >= u64::from(u32::MAX) {
                u32::MAX
            } else {
                rec.local_header_offset as u32
            });
            cd_buf.put_slice(&rec.name);

            if need_rec_z64 {
                cd_buf.put_u16_le(0x0001); // ZIP64 extra field ID
                cd_buf.put_u16_le(24);
                cd_buf.put_u64_le(rec.size);
                cd_buf.put_u64_le(rec.size);
                cd_buf.put_u64_le(rec.local_header_offset);
            }

            if cd_buf.len() >= CHUNK_SIZE && !self.send_bytes(cd_buf.split().freeze()) {
                return;
            }
        }

        let cd_size = (self.offset - cd_offset) + cd_buf.len() as u64;
        if cd_size >= u64::from(u32::MAX) {
            need_zip64 = true;
        }

        if need_zip64 {
            let z64_eocd_offset = self.offset + cd_buf.len() as u64;
            let count = records.len() as u64;
            // ZIP64 End of Central Directory Record
            cd_buf.put_u32_le(0x0606_4b50);
            cd_buf.put_u64_le(44);
            cd_buf.put_u16_le(45);
            cd_buf.put_u16_le(45);
            cd_buf.put_u32_le(0);
            cd_buf.put_u32_le(0);
            cd_buf.put_u64_le(count);
            cd_buf.put_u64_le(count);
            cd_buf.put_u64_le(cd_size);
            cd_buf.put_u64_le(cd_offset);

            // ZIP64 End of Central Directory Locator
            cd_buf.put_u32_le(0x0706_4b50);
            cd_buf.put_u32_le(0);
            cd_buf.put_u64_le(z64_eocd_offset);
            cd_buf.put_u32_le(1);
        }

        let count_u16 = records.len().min(u16::MAX as usize) as u16;
        cd_buf.put_u32_le(0x0605_4b50);
        cd_buf.put_u16_le(0);
        cd_buf.put_u16_le(0);
        cd_buf.put_u16_le(count_u16);
        cd_buf.put_u16_le(count_u16);
        cd_buf.put_u32_le(if cd_size >= u64::from(u32::MAX) {
            u32::MAX
        } else {
            cd_size as u32
        });
        cd_buf.put_u32_le(if cd_offset >= u64::from(u32::MAX) {
            u32::MAX
        } else {
            cd_offset as u32
        });
        cd_buf.put_u16_le(0);

        let _ = self.send_bytes(cd_buf.freeze());
    }
}

fn path_within_root(canonical_root: &Path, path: &Path) -> bool {
    std::fs::canonicalize(path)
        .map(|c| c.starts_with(canonical_root))
        .unwrap_or(false)
}

fn normalize_archive_name(rel: &Path) -> String {
    rel.components()
        .filter_map(|c| match c {
            std::path::Component::Normal(os) => os.to_str(),
            _ => None,
        })
        .collect::<Vec<_>>()
        .join("/")
}

fn write_tree(
    writer: &mut ZipStreamWriter,
    canonical_root: &Path,
    target: &Path,
    prefix: &str,
    hidden: &[String],
) -> bool {
    let walker = WalkDir::new(target).sort_by_file_name().into_iter();
    for entry in walker.filter_entry(|e| {
        if e.depth() == 0 {
            return true;
        }
        let name = e.file_name().to_string_lossy();
        if is_hidden(&name, hidden) {
            return false;
        }
        path_within_root(canonical_root, e.path())
    }) {
        let Ok(entry) = entry else {
            continue;
        };
        if entry.depth() == 0 {
            continue;
        }
        let Ok(rel) = entry.path().strip_prefix(target) else {
            continue;
        };
        let rel_norm = normalize_archive_name(rel);
        if rel_norm.is_empty() {
            continue;
        }
        let archive_path = if prefix.is_empty() {
            rel_norm
        } else {
            format!("{prefix}/{rel_norm}")
        };

        if entry.file_type().is_dir() {
            if !writer.write_dir_entry(&archive_path) {
                return false;
            }
        } else if entry.file_type().is_file()
            && !writer.write_file_entry(&archive_path, entry.path())
        {
            return false;
        }
    }
    true
}

fn make_zip_response(
    rx: mpsc::Receiver<Result<Bytes, std::io::Error>>,
    archive_name: &str,
) -> Response {
    let stream = stream::unfold(rx, |mut rx| async move {
        rx.recv().await.map(|item| (item, rx))
    });
    let safe_ascii = archive_name
        .chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || "-_.".contains(c) {
                c
            } else {
                '_'
            }
        })
        .collect::<String>();
    let encoded_name = utf8_percent_encode(archive_name, RFC5987_ENCODE_SET).to_string();
    let disp = format!("attachment; filename=\"{safe_ascii}\"; filename*=UTF-8''{encoded_name}");

    Response::builder()
        .status(StatusCode::OK)
        .header(header::CONTENT_TYPE, "application/zip")
        .header(header::CONTENT_DISPOSITION, disp)
        .header(header::CACHE_CONTROL, "no-store")
        .body(Body::from_stream(stream))
        .unwrap_or_else(|_| StatusCode::INTERNAL_SERVER_ERROR.into_response())
}

pub fn stream_directory_zip(
    root: PathBuf,
    target: PathBuf,
    hidden: Vec<String>,
    archive_name: String,
) -> Response {
    let (tx, rx) = mpsc::channel::<Result<Bytes, std::io::Error>>(16);
    tokio::task::spawn_blocking(move || {
        let canonical_root = std::fs::canonicalize(&root).unwrap_or(root);
        let mut writer = ZipStreamWriter::new(tx);
        write_tree(&mut writer, &canonical_root, &target, "", &hidden);
        writer.finish();
    });
    make_zip_response(rx, &archive_name)
}

pub fn stream_selected_zip(
    root: PathBuf,
    base_dir: PathBuf,
    rel_paths: Vec<String>,
    hidden: Vec<String>,
    archive_name: String,
) -> Response {
    let (tx, rx) = mpsc::channel::<Result<Bytes, std::io::Error>>(16);
    tokio::task::spawn_blocking(move || {
        let canonical_root = std::fs::canonicalize(&root).unwrap_or(root);
        let mut writer = ZipStreamWriter::new(tx);
        for rel in rel_paths {
            let clean = rel.trim_matches('/');
            if clean.is_empty() || clean.contains("..") || clean.contains('\\') {
                continue;
            }
            let candidate = base_dir.join(clean);
            if !path_within_root(&canonical_root, &candidate) {
                continue;
            }
            let name = candidate
                .file_name()
                .map(|s| s.to_string_lossy().into_owned())
                .unwrap_or_else(|| clean.to_owned());
            if is_hidden(&name, &hidden) {
                continue;
            }
            if candidate.is_dir() {
                if !writer.write_dir_entry(&name) {
                    return;
                }
                if !write_tree(&mut writer, &canonical_root, &candidate, &name, &hidden) {
                    return;
                }
            } else if candidate.is_file() && !writer.write_file_entry(&name, &candidate) {
                return;
            }
        }
        writer.finish();
    });
    make_zip_response(rx, &archive_name)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn streams_valid_zip_with_nested_utf8_and_empty_dir() {
        let temp = std::env::temp_dir().join(format!(
            "ttyw_zip_test_{}",
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        std::fs::create_dir_all(temp.join("sub/empty")).unwrap();
        std::fs::write(temp.join("hello.txt"), b"hello world").unwrap();
        std::fs::write(temp.join("sub/测试.txt"), "你好 zip".as_bytes()).unwrap();
        std::fs::write(temp.join(".hidden"), b"secret").unwrap();

        let resp = stream_directory_zip(
            temp.clone(),
            temp.clone(),
            vec![".hidden".to_owned()],
            "archive.zip".to_owned(),
        );
        assert_eq!(resp.status(), StatusCode::OK);
        let bytes = axum::body::to_bytes(resp.into_body(), usize::MAX)
            .await
            .unwrap();

        // Check EOCD signature near the end (last 22 bytes when comment len ==
        // 0)
        assert!(bytes.len() >= 22);
        let eocd_pos = bytes.len() - 22;
        assert_eq!(&bytes[eocd_pos..eocd_pos + 4], &[0x50, 0x4b, 0x05, 0x06]);
        let entries_total = u16::from_le_bytes([bytes[eocd_pos + 10], bytes[eocd_pos + 11]]);
        // sub/, sub/empty/, sub/测试.txt, hello.txt => 4 entries (.hidden
        // excluded)
        assert_eq!(entries_total, 4);

        let raw_str = String::from_utf8_lossy(&bytes);
        assert!(raw_str.contains("hello.txt"));
        assert!(raw_str.contains("hello world"));
        assert!(raw_str.contains("sub/empty/"));
        assert!(raw_str.contains("sub/测试.txt"));
        assert!(!raw_str.contains(".hidden"));

        let _ = std::fs::remove_dir_all(&temp);
    }
}

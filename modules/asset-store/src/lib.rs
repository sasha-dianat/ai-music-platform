//! Filesystem-backed immutable SHA-256 content-addressed storage.

use std::{
    fs::{self, File, OpenOptions},
    io::{ErrorKind, Read, Seek, SeekFrom, Write},
    path::{Path, PathBuf},
    sync::atomic::{AtomicU64, Ordering},
};

use amp_types::{
    AssetPutResult, AssetRead, ContractError, ErrorCode, ImmutableAssetStore, Sha256Digest,
};
use sha2::{Digest, Sha256};

static TEMP_SEQUENCE: AtomicU64 = AtomicU64::new(0);

/// A durable, immutable, flat object directory keyed by lowercase SHA-256 hex.
#[derive(Debug)]
pub struct FsAssetStore {
    objects: PathBuf,
}

impl FsAssetStore {
    /// Creates or opens an asset store rooted at `root`.
    ///
    /// # Errors
    ///
    /// Returns an I/O error when the store directories cannot be created or synchronized.
    pub fn new(root: impl AsRef<Path>) -> Result<Self, ContractError> {
        let root = root.as_ref();
        fs::create_dir_all(root).map_err(|_| io_error("asset_store.root.create"))?;
        let objects = root.join("objects");
        fs::create_dir_all(&objects).map_err(|_| io_error("asset_store.objects.create"))?;
        sync_directory(root)?;
        sync_directory(&objects)?;
        Ok(Self { objects })
    }

    fn object_path(&self, hash: Sha256Digest) -> PathBuf {
        let name = hash.to_prefixed_hex();
        self.objects.join(&name["sha256:".len()..])
    }

    fn create_staging_file(&self) -> Result<(TempFile, File), ContractError> {
        for _ in 0..1_024 {
            let sequence = TEMP_SEQUENCE.fetch_add(1, Ordering::Relaxed);
            let path = self
                .objects
                .join(format!(".tmp-{}-{sequence}", std::process::id()));
            match OpenOptions::new().write(true).create_new(true).open(&path) {
                Ok(file) => return Ok((TempFile::new(path), file)),
                Err(error) if error.kind() == ErrorKind::AlreadyExists => {}
                Err(_) => return Err(io_error("asset_store.staging.create")),
            }
        }
        Err(io_error("asset_store.staging.exhausted"))
    }

    fn verify_path(path: &Path, expected: Sha256Digest) -> Result<u64, ContractError> {
        let mut file = File::open(path).map_err(|error| match error.kind() {
            ErrorKind::NotFound => ContractError::new(ErrorCode::MissingAsset, "asset.hash", false),
            _ => io_error("asset_store.object.open"),
        })?;
        Self::verify_file(&mut file, expected)
    }

    fn verify_file(file: &mut File, expected: Sha256Digest) -> Result<u64, ContractError> {
        let mut hasher = Sha256::new();
        let mut byte_length = 0_u64;
        let mut buffer = vec![0_u8; 64 * 1_024];
        loop {
            let count = file
                .read(&mut buffer)
                .map_err(|_| io_error("asset_store.object.read"))?;
            if count == 0 {
                break;
            }
            hasher.update(&buffer[..count]);
            byte_length = byte_length
                .checked_add(u64::try_from(count).map_err(|_| {
                    ContractError::new(ErrorCode::NumericOverflow, "asset.byte_length", false)
                })?)
                .ok_or_else(|| {
                    ContractError::new(ErrorCode::NumericOverflow, "asset.byte_length", false)
                })?;
        }
        let actual = Sha256Digest::from_array(hasher.finalize().into());
        if actual != expected {
            return Err(ContractError::new(
                ErrorCode::IntegrityFailure,
                "asset.content_hash",
                false,
            ));
        }
        Ok(byte_length)
    }
}

impl ImmutableAssetStore for FsAssetStore {
    fn put(&self, source: &mut dyn Read) -> Result<AssetPutResult, ContractError> {
        let (mut temporary, mut file) = self.create_staging_file()?;
        let mut hasher = Sha256::new();
        let mut byte_length = 0_u64;
        let mut buffer = vec![0_u8; 64 * 1_024];
        loop {
            let count = source
                .read(&mut buffer)
                .map_err(|_| io_error("asset_store.source.read"))?;
            if count == 0 {
                break;
            }
            file.write_all(&buffer[..count])
                .map_err(|_| io_error("asset_store.staging.write"))?;
            hasher.update(&buffer[..count]);
            byte_length = byte_length
                .checked_add(u64::try_from(count).map_err(|_| {
                    ContractError::new(ErrorCode::NumericOverflow, "asset.byte_length", false)
                })?)
                .ok_or_else(|| {
                    ContractError::new(ErrorCode::NumericOverflow, "asset.byte_length", false)
                })?;
        }
        file.sync_all()
            .map_err(|_| io_error("asset_store.staging.sync"))?;
        drop(file);

        let content_hash = Sha256Digest::from_array(hasher.finalize().into());
        let destination = self.object_path(content_hash);
        let deduplicated = match fs::hard_link(temporary.path(), &destination) {
            Ok(()) => {
                sync_directory(&self.objects)?;
                false
            }
            Err(error) if error.kind() == ErrorKind::AlreadyExists => {
                let existing_length = Self::verify_path(&destination, content_hash)?;
                if existing_length != byte_length {
                    return Err(ContractError::new(
                        ErrorCode::IntegrityFailure,
                        "asset.byte_length",
                        false,
                    ));
                }
                true
            }
            Err(_) => return Err(io_error("asset_store.object.promote")),
        };
        temporary.remove()?;
        sync_directory(&self.objects)?;
        Ok(AssetPutResult {
            content_hash,
            byte_length,
            deduplicated,
        })
    }

    fn open(&self, hash: Sha256Digest) -> Result<Box<dyn AssetRead>, ContractError> {
        let mut file = File::open(self.object_path(hash)).map_err(|error| match error.kind() {
            ErrorKind::NotFound => ContractError::new(ErrorCode::MissingAsset, "asset.hash", false),
            _ => io_error("asset_store.object.open_verified"),
        })?;
        Self::verify_file(&mut file, hash)?;
        file.seek(SeekFrom::Start(0))
            .map_err(|_| io_error("asset_store.object.rewind"))?;
        Ok(Box::new(file))
    }

    fn verify(&self, hash: Sha256Digest) -> Result<u64, ContractError> {
        Self::verify_path(&self.object_path(hash), hash)
    }
}

#[derive(Debug)]
struct TempFile {
    path: PathBuf,
    removed: bool,
}

impl TempFile {
    fn new(path: PathBuf) -> Self {
        Self {
            path,
            removed: false,
        }
    }

    fn path(&self) -> &Path {
        &self.path
    }

    fn remove(&mut self) -> Result<(), ContractError> {
        fs::remove_file(&self.path).map_err(|_| io_error("asset_store.staging.remove"))?;
        self.removed = true;
        Ok(())
    }
}

impl Drop for TempFile {
    fn drop(&mut self) {
        if !self.removed {
            let _ = fs::remove_file(&self.path);
        }
    }
}

#[cfg(unix)]
fn sync_directory(path: &Path) -> Result<(), ContractError> {
    File::open(path)
        .and_then(|directory| directory.sync_all())
        .map_err(|_| io_error("asset_store.directory.sync"))
}

#[cfg(not(unix))]
fn sync_directory(_path: &Path) -> Result<(), ContractError> {
    Ok(())
}

fn io_error(path: &'static str) -> ContractError {
    ContractError::new(ErrorCode::Io, path, true)
}

#[cfg(test)]
mod tests {
    use std::io::{Cursor, Read as _};

    use super::*;

    fn test_root(name: &str) -> PathBuf {
        std::env::temp_dir().join(format!(
            "amp-asset-store-{name}-{}-{}",
            std::process::id(),
            TEMP_SEQUENCE.fetch_add(1, Ordering::Relaxed)
        ))
    }

    #[test]
    fn duplicate_put_is_deduplicated_and_reopen_reads_verified_bytes() {
        let root = test_root("duplicate");
        let store = FsAssetStore::new(&root).expect("store");
        let bytes = b"immutable audio payload";
        let first = store.put(&mut Cursor::new(bytes)).expect("first put");
        let second = store.put(&mut Cursor::new(bytes)).expect("second put");
        assert!(!first.deduplicated);
        assert!(second.deduplicated);
        assert_eq!(first.content_hash, second.content_hash);
        assert_eq!(store.verify(first.content_hash).expect("verify"), 23);

        let reopened = FsAssetStore::new(&root).expect("reopen");
        let mut reader = reopened.open(first.content_hash).expect("open");
        let mut actual = Vec::new();
        reader.read_to_end(&mut actual).expect("read");
        assert_eq!(actual, bytes);
        drop(reader);
        drop(reopened);
        drop(store);
        fs::remove_dir_all(root).expect("cleanup");
    }

    #[test]
    fn corruption_is_detected_and_never_overwritten() {
        let root = test_root("corruption");
        let store = FsAssetStore::new(&root).expect("store");
        let bytes = b"original";
        let result = store.put(&mut Cursor::new(bytes)).expect("put");
        let object = store.object_path(result.content_hash);
        fs::write(&object, b"corrupt").expect("corrupt fixture");

        let verify_error = store.verify(result.content_hash).expect_err("corrupt");
        assert_eq!(verify_error.code, ErrorCode::IntegrityFailure);
        let put_error = store
            .put(&mut Cursor::new(bytes))
            .expect_err("must not overwrite corrupt destination");
        assert_eq!(put_error.code, ErrorCode::IntegrityFailure);
        assert_eq!(fs::read(object).expect("object remains"), b"corrupt");
        drop(store);
        fs::remove_dir_all(root).expect("cleanup");
    }
}

use std::path::{Path, PathBuf};
use std::sync::Arc;

use futures_util::StreamExt;
use object_store::aws::AmazonS3Builder;
use object_store::path::Path as ObjectPath;
use object_store::{ClientOptions, ObjectMeta, ObjectStore, ObjectStoreExt};
use tokio::io::AsyncWriteExt;

use crate::{ExportError, ExportRequest, S3Config, validate_relative_path};

const MAX_CONCURRENT_DOWNLOADS: usize = 8;

#[derive(Clone, Copy, Debug, Default)]
pub struct StorageCounts {
    pub documents: u64,
    pub bytes: u64,
    pub skipped: bool,
}

impl StorageCounts {
    pub const fn skipped() -> Self {
        Self {
            documents: 0,
            bytes: 0,
            skipped: true,
        }
    }
}

pub async fn download_external_documents(
    config: &S3Config,
    output_dir: &Path,
    request: &ExportRequest,
) -> Result<StorageCounts, ExportError> {
    request.cancellation.check()?;
    let mut builder = AmazonS3Builder::new()
        .with_bucket_name(&config.bucket)
        .with_region(&config.region)
        .with_access_key_id(config.access_key_id.expose())
        .with_secret_access_key(config.secret_access_key.expose());
    if let Some(token) = &config.session_token {
        builder = builder.with_token(token.expose());
    }
    if let Some(endpoint) = &config.endpoint {
        let client_options = ClientOptions::new().with_allow_http(endpoint.starts_with("http://"));
        builder = builder
            .with_endpoint(endpoint)
            .with_virtual_hosted_style_request(false)
            .with_client_options(client_options);
    }
    let store: Arc<dyn ObjectStore> =
        Arc::new(builder.build().map_err(ExportError::StorageConfiguration)?);
    let prefix = config
        .prefix
        .as_deref()
        .filter(|value| !value.is_empty())
        .map(ObjectPath::from);
    let mut listing = store.list(prefix.as_ref());
    let mut counts = StorageCounts::default();
    let mut pending_batch: Vec<(ObjectMeta, PathBuf)> =
        Vec::with_capacity(MAX_CONCURRENT_DOWNLOADS);

    loop {
        request.cancellation.check()?;
        let next = tokio::time::timeout(request.network_timeout, listing.next())
            .await
            .map_err(|_| ExportError::StorageTimeout)?;
        let Some(meta) = next else {
            break;
        };
        let meta = meta.map_err(ExportError::Storage)?;
        let relative = object_key_path(meta.location.as_ref())?;
        // Flush pending downloads if the new key overlaps any ancestor/descendant path
        // (e.g. an S3 0-byte folder marker `reports/` alongside `reports/file.pdf`).
        let overlaps_pending = pending_batch.iter().any(|(_, queued)| {
            queued == &relative || queued.starts_with(&relative) || relative.starts_with(queued)
        });
        if overlaps_pending || pending_batch.len() >= MAX_CONCURRENT_DOWNLOADS {
            flush_batch(&store, output_dir, request, &mut pending_batch, &mut counts).await?;
        }
        pending_batch.push((meta, relative));
    }
    flush_batch(&store, output_dir, request, &mut pending_batch, &mut counts).await?;
    Ok(counts)
}

async fn flush_batch(
    store: &Arc<dyn ObjectStore>,
    output_dir: &Path,
    request: &ExportRequest,
    batch: &mut Vec<(ObjectMeta, PathBuf)>,
    counts: &mut StorageCounts,
) -> Result<(), ExportError> {
    if batch.is_empty() {
        return Ok(());
    }
    let items = std::mem::take(batch);
    let mut scheduled = Vec::with_capacity(items.len());
    for (meta, relative) in items {
        request.cancellation.check()?;
        let target = output_dir.join(&relative);
        if meta.size == 0
            && tokio::fs::symlink_metadata(&target)
                .await
                .is_ok_and(|existing| existing.is_dir())
        {
            continue;
        }
        // If an earlier 0-byte folder marker created a regular file where a parent directory
        // must live, replace that 0-byte marker file with a directory and undo its count.
        let mut ancestor = output_dir.to_path_buf();
        let components: Vec<_> = relative.components().collect();
        if components.len() > 1 {
            for component in &components[..components.len() - 1] {
                ancestor.push(component);
                if let Ok(existing) = tokio::fs::symlink_metadata(&ancestor).await
                    && existing.is_file()
                    && existing.len() == 0
                {
                    tokio::fs::remove_file(&ancestor).await?;
                    counts.documents = counts.documents.saturating_sub(1);
                }
            }
        }
        if let Some(parent) = target.parent() {
            tokio::fs::create_dir_all(parent).await?;
        }
        scheduled.push((meta.location, target));
    }

    let mut stream = futures_util::stream::iter(scheduled)
        .map(|(location, target)| {
            let store = Arc::clone(store);
            async move { download_one(&store, location, target, request).await }
        })
        .buffer_unordered(MAX_CONCURRENT_DOWNLOADS);

    while let Some(result) = stream.next().await {
        let bytes = result?;
        counts.bytes = counts
            .bytes
            .checked_add(bytes)
            .ok_or(tidas_runtime::RuntimeError::SizeOverflow)?;
        counts.documents = counts
            .documents
            .checked_add(1)
            .ok_or(tidas_runtime::RuntimeError::SizeOverflow)?;
    }
    Ok(())
}

async fn download_one(
    store: &Arc<dyn ObjectStore>,
    location: ObjectPath,
    target: PathBuf,
    request: &ExportRequest,
) -> Result<u64, ExportError> {
    request.cancellation.check()?;
    let result = tokio::time::timeout(request.network_timeout, store.get(&location))
        .await
        .map_err(|_| ExportError::StorageTimeout)?
        .map_err(ExportError::Storage)?;
    let mut chunks = result.into_stream();
    let mut file = tokio::fs::File::create(&target).await?;
    let mut total_bytes = 0_u64;
    while let Some(chunk) = tokio::time::timeout(request.network_timeout, chunks.next())
        .await
        .map_err(|_| ExportError::StorageTimeout)?
    {
        request.cancellation.check()?;
        let chunk = chunk.map_err(ExportError::Storage)?;
        let chunk_len =
            u64::try_from(chunk.len()).map_err(|_| tidas_runtime::RuntimeError::SizeOverflow)?;
        let reservation = request.memory_budget.reserve(chunk_len)?;
        file.write_all(&chunk).await?;
        total_bytes = total_bytes
            .checked_add(chunk_len)
            .ok_or(tidas_runtime::RuntimeError::SizeOverflow)?;
        drop(reservation);
    }
    file.flush().await?;
    Ok(total_bytes)
}

fn object_key_path(key: &str) -> Result<PathBuf, ExportError> {
    // S3 keys always use `/` as their hierarchy delimiter. Reject `\` before
    // converting to a platform path so Windows cannot reinterpret an unsafe key
    // as an otherwise-valid path.
    if key.contains('\\') {
        return Err(ExportError::UnsafePath(PathBuf::from(key)));
    }
    let path = PathBuf::from(key);
    validate_relative_path(&path)?;
    Ok(path)
}

#[cfg(test)]
mod tests {
    use std::fmt::Write as _;
    use std::io::{Read, Write};
    use std::net::TcpListener;
    use std::thread;
    use std::time::Duration;

    use tidas_runtime::{CancellationToken, MemoryBudget};

    use super::*;
    use crate::{ExportFormat, SecretString};

    #[test]
    fn object_keys_with_backslashes_are_rejected_before_platform_path_parsing() {
        assert!(matches!(
            object_key_path("external_docs/a\\b.txt"),
            Err(ExportError::UnsafePath(_))
        ));
    }

    fn spawn_mock_s3(
        pages: Vec<Vec<(String, Vec<u8>)>>,
        stall: bool,
    ) -> (u16, thread::JoinHandle<()>) {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let port = listener.local_addr().unwrap().port();
        let mut objects = std::collections::BTreeMap::new();
        for page in &pages {
            for (key, body) in page {
                objects.insert(key.clone(), body.clone());
            }
        }
        let expected_requests = if stall {
            1
        } else {
            pages.len()
                + objects.iter().filter(|(k, _)| !k.ends_with('/')).count()
                + usize::from(pages.iter().flatten().any(|(k, _)| k.ends_with('/')))
        };
        let handle = thread::spawn(move || {
            listener.set_nonblocking(false).unwrap();
            for _ in 0..expected_requests {
                let Ok((mut stream, _)) = listener.accept() else {
                    break;
                };
                if stall {
                    thread::sleep(Duration::from_millis(400));
                    break;
                }
                let mut buf = [0_u8; 4096];
                let n = stream.read(&mut buf).unwrap_or(0);
                if n == 0 {
                    continue;
                }
                let req = String::from_utf8_lossy(&buf[..n]);
                let first_line = req.lines().next().unwrap_or("");
                let target = first_line.split_whitespace().nth(1).unwrap_or("/");
                if target.contains("list-type=2") {
                    let page_idx = usize::from(target.contains("continuation-token=page2"));
                    let entries = pages.get(page_idx).cloned().unwrap_or_default();
                    let truncated = page_idx + 1 < pages.len();
                    let mut xml = String::from(
                        r#"<?xml version="1.0" encoding="UTF-8"?><ListBucketResult xmlns="http://s3.amazonaws.com/doc/2006-03-01/"><Name>bucket</Name>"#,
                    );
                    let _ = write!(xml, "<IsTruncated>{truncated}</IsTruncated>");
                    if truncated {
                        xml.push_str("<NextContinuationToken>page2</NextContinuationToken>");
                    }
                    for (key, body) in &entries {
                        let _ = write!(
                            xml,
                            "<Contents><Key>{key}</Key><LastModified>2026-01-01T00:00:00.000Z</LastModified><ETag>\"abc\"</ETag><Size>{}</Size></Contents>",
                            body.len()
                        );
                    }
                    xml.push_str("</ListBucketResult>");
                    let resp = format!(
                        "HTTP/1.1 200 OK\r\nContent-Type: application/xml\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
                        xml.len(),
                        xml
                    );
                    let _ = stream.write_all(resp.as_bytes());
                } else {
                    let key = target
                        .split('?')
                        .next()
                        .unwrap_or("")
                        .trim_start_matches("/bucket/");
                    let body = objects
                        .get(key)
                        .or_else(|| objects.get(&format!("{key}/")))
                        .cloned()
                        .unwrap_or_default();
                    let header = format!(
                        "HTTP/1.1 200 OK\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
                        body.len()
                    );
                    let _ = stream.write_all(header.as_bytes());
                    let _ = stream.write_all(&body);
                }
            }
        });
        (port, handle)
    }

    fn test_s3_config(port: u16) -> S3Config {
        S3Config {
            bucket: "bucket".to_owned(),
            region: "us-east-1".to_owned(),
            endpoint: Some(format!("http://127.0.0.1:{port}")),
            prefix: None,
            access_key_id: SecretString::new("test-key"),
            secret_access_key: SecretString::new("test-secret"),
            session_token: None,
        }
    }

    #[test]
    fn download_handles_paginated_s3_and_folder_markers_in_both_orders() {
        let dir = tempfile::tempdir().unwrap();
        let pages = vec![
            vec![
                ("reports/".to_owned(), Vec::new()),
                ("reports/lca.pdf".to_owned(), b"pdf-bytes".to_vec()),
                ("empty.txt".to_owned(), Vec::new()),
            ],
            vec![
                ("nested/doc.txt".to_owned(), b"hello".to_vec()),
                ("nested/".to_owned(), Vec::new()),
            ],
        ];
        let (port, handle) = spawn_mock_s3(pages, false);
        let req = ExportRequest::new(
            SecretString::new("postgresql://unused"),
            dir.path().join("out.zip"),
            ExportFormat::Tidas,
            CancellationToken::default(),
            MemoryBudget::new(8 * 1024 * 1024),
            8,
        );
        let rt = tokio::runtime::Builder::new_multi_thread()
            .enable_all()
            .build()
            .unwrap();
        let out_dir = dir.path().join("external_docs");
        let counts = rt
            .block_on(download_external_documents(
                &test_s3_config(port),
                &out_dir,
                &req,
            ))
            .unwrap();
        let _ = handle.join();

        assert_eq!(counts.documents, 3);
        assert_eq!(counts.bytes, 14);
        assert_eq!(
            std::fs::read(out_dir.join("reports/lca.pdf")).unwrap(),
            b"pdf-bytes"
        );
        assert_eq!(
            std::fs::read(out_dir.join("nested/doc.txt")).unwrap(),
            b"hello"
        );
        assert_eq!(std::fs::read(out_dir.join("empty.txt")).unwrap(), b"");
    }

    #[test]
    fn download_times_out_when_s3_stalls() {
        let dir = tempfile::tempdir().unwrap();
        let (port, handle) = spawn_mock_s3(vec![], true);
        let mut req = ExportRequest::new(
            SecretString::new("postgresql://unused"),
            dir.path().join("out.zip"),
            ExportFormat::Tidas,
            CancellationToken::default(),
            MemoryBudget::new(8 * 1024 * 1024),
            8,
        );
        req.network_timeout = Duration::from_millis(80);
        let rt = tokio::runtime::Builder::new_multi_thread()
            .enable_all()
            .build()
            .unwrap();
        let err = rt
            .block_on(download_external_documents(
                &test_s3_config(port),
                &dir.path().join("external_docs"),
                &req,
            ))
            .unwrap_err();
        let _ = handle.join();
        assert!(matches!(err, ExportError::StorageTimeout), "{err:?}");
    }
}

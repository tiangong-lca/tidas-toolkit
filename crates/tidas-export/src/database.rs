use std::future::Future;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use futures_util::{StreamExt, pin_mut};
use serde_json::Value;
use tidas_runtime::{CancellationToken, MemoryReservation};
use tokio::sync::mpsc;
use tokio_postgres::error::SqlState;
use tokio_postgres::types::ToSql;
use tokio_postgres::{Client, Config, Row};
use tokio_postgres_rustls::MakeRustlsConnect;

use crate::{ExportError, ExportRequest, write_record};

const CANCEL_POLL_INTERVAL: Duration = Duration::from_millis(50);

async fn await_db<F, T>(
    future: F,
    timeout: Duration,
    cancellation: &CancellationToken,
) -> Result<T, ExportError>
where
    F: Future<Output = T>,
{
    let deadline = Instant::now() + timeout;
    pin_mut!(future);
    loop {
        cancellation.check()?;
        let now = Instant::now();
        if now >= deadline {
            return Err(ExportError::DatabaseTimeout);
        }
        let slice = (deadline - now).min(CANCEL_POLL_INTERVAL);
        if let Ok(value) = tokio::time::timeout(slice, &mut future).await {
            return Ok(value);
        }
    }
}

const CATEGORIES: &[&str] = &[
    "contacts",
    "flows",
    "flowproperties",
    "processes",
    "sources",
    "unitgroups",
    "lciamethods",
    "lifecyclemodels",
];
const RECORD_MEMORY_OVERHEAD: u64 = 1024;

#[derive(Clone, Debug, Default)]
pub struct DatabaseCounts {
    pub common: u64,
    pub category: u64,
    pub warnings: Vec<String>,
}

struct DatabaseRecord {
    relative_stem: PathBuf,
    json: Vec<u8>,
    common: bool,
    _reservation: MemoryReservation,
}

pub async fn export_records(
    request: &ExportRequest,
    package_dir: &Path,
) -> Result<DatabaseCounts, ExportError> {
    let (tls, _certificate_warnings) =
        MakeRustlsConnect::with_native_certs().map_err(|_| ExportError::DatabaseTlsRoots)?;
    let mut pg_config: Config = request
        .database_url
        .expose()
        .parse()
        .map_err(ExportError::DatabaseConnect)?;
    pg_config.connect_timeout(request.network_timeout);
    let (client, connection) = await_db(
        pg_config.connect(tls),
        request.network_timeout,
        &request.cancellation,
    )
    .await?
    .map_err(ExportError::DatabaseConnect)?;
    let connection_task = tokio::spawn(connection);
    let (sender, mut receiver) = mpsc::channel(request.queue_capacity);
    let producer_request = request.clone();
    let producer =
        tokio::spawn(async move { produce_snapshot(client, sender, &producer_request).await });

    let mut counts = DatabaseCounts::default();
    while let Some(record) = receiver.recv().await {
        request.cancellation.check()?;
        write_record(
            package_dir,
            &record.relative_stem,
            &record.json,
            request.format,
            &request.cancellation,
        )?;
        if record.common {
            counts.common += 1;
        } else {
            counts.category += 1;
        }
    }
    let producer_result = producer.await?;
    if let Err(error) = producer_result {
        connection_task.abort();
        return Err(error);
    }
    counts.warnings = producer_result.expect("checked ok");
    connection_task.await?.map_err(ExportError::Database)?;
    Ok(counts)
}

async fn produce_snapshot(
    client: Client,
    sender: mpsc::Sender<DatabaseRecord>,
    request: &ExportRequest,
) -> Result<Vec<String>, ExportError> {
    let mut warnings = Vec::new();
    await_db(
        client.batch_execute("BEGIN TRANSACTION ISOLATION LEVEL REPEATABLE READ READ ONLY"),
        request.network_timeout,
        &request.cancellation,
    )
    .await?
    .map_err(ExportError::Database)?;
    let mut common_emitted = 0_u64;
    stream_query(
        &client,
        "SELECT file_name::text, json_ordered FROM ilcd ORDER BY file_name::text",
        true,
        None,
        &sender,
        request,
        &mut common_emitted,
    )
    .await?;
    for category in CATEGORIES {
        request.cancellation.check()?;
        await_db(
            client.batch_execute("SAVEPOINT tidas_export_category"),
            request.network_timeout,
            &request.cancellation,
        )
        .await?
        .map_err(ExportError::Database)?;
        let query = format!(
            "SELECT id::text, json_ordered, version::text FROM {category} \
             WHERE state_code = 100 ORDER BY id::text, version::text"
        );
        let mut emitted_rows = 0_u64;
        match stream_query(
            &client,
            &query,
            false,
            Some(category),
            &sender,
            request,
            &mut emitted_rows,
        )
        .await
        {
            Ok(()) => {
                await_db(
                    client.batch_execute("RELEASE SAVEPOINT tidas_export_category"),
                    request.network_timeout,
                    &request.cancellation,
                )
                .await?
                .map_err(ExportError::Database)?;
            }
            Err(ExportError::Database(error))
                if should_skip_missing_category(error.code(), emitted_rows) =>
            {
                await_db(
                    client.batch_execute(
                        "ROLLBACK TO SAVEPOINT tidas_export_category; \
                         RELEASE SAVEPOINT tidas_export_category",
                    ),
                    request.network_timeout,
                    &request.cancellation,
                )
                .await?
                .map_err(ExportError::Database)?;
                warnings.push(format!(
                    "Database category '{category}' was skipped because table '{category}' does not exist (SQLSTATE 42P01)."
                ));
            }
            Err(error) => return Err(error),
        }
    }
    await_db(
        client.batch_execute("COMMIT"),
        request.network_timeout,
        &request.cancellation,
    )
    .await?
    .map_err(ExportError::Database)?;
    Ok(warnings)
}

fn should_skip_missing_category(code: Option<&SqlState>, emitted_rows: u64) -> bool {
    emitted_rows == 0 && code == Some(&SqlState::UNDEFINED_TABLE)
}

async fn stream_query(
    client: &Client,
    query: &str,
    common: bool,
    category: Option<&str>,
    sender: &mpsc::Sender<DatabaseRecord>,
    request: &ExportRequest,
    emitted_rows: &mut u64,
) -> Result<(), ExportError> {
    let parameters = std::iter::empty::<&(dyn ToSql + Sync)>();
    let rows = await_db(
        client.query_raw(query, parameters),
        request.network_timeout,
        &request.cancellation,
    )
    .await?
    .map_err(ExportError::Database)?;
    pin_mut!(rows);
    while let Some(row) =
        await_db(rows.next(), request.network_timeout, &request.cancellation).await?
    {
        request.cancellation.check()?;
        let row = row.map_err(ExportError::Database)?;
        let record = decode_row(&row, common, category, request)?;
        *emitted_rows = emitted_rows.saturating_add(1);
        sender
            .send(record)
            .await
            .map_err(|_| ExportError::Runtime(tidas_runtime::RuntimeError::QueueDisconnected))?;
    }
    Ok(())
}

fn decode_row(
    row: &Row,
    common: bool,
    category: Option<&str>,
    request: &ExportRequest,
) -> Result<DatabaseRecord, ExportError> {
    let id: String = row.try_get(0).map_err(ExportError::Database)?;
    let payload: Value = row.try_get(1).map_err(ExportError::Database)?;
    let relative_stem = if common {
        PathBuf::from(id)
    } else {
        let version: String = row.try_get(2).map_err(ExportError::Database)?;
        PathBuf::from(category.expect("category records always have a category"))
            .join(format!("{id}_{version}"))
    };
    let mut json = serde_json::to_vec_pretty(&payload)?;
    json.push(b'\n');
    let estimated_bytes = u64::try_from(json.len())
        .map_err(|_| tidas_runtime::RuntimeError::SizeOverflow)?
        .saturating_add(
            u64::try_from(relative_stem.as_os_str().len())
                .map_err(|_| tidas_runtime::RuntimeError::SizeOverflow)?,
        )
        .saturating_add(RECORD_MEMORY_OVERHEAD);
    let reservation = request.memory_budget.reserve(estimated_bytes)?;
    Ok(DatabaseRecord {
        relative_stem,
        json,
        common,
        _reservation: reservation,
    })
}

#[cfg(test)]
mod tests {
    use std::fs;
    use std::io::{Read, Write};
    use std::net::{TcpListener, TcpStream};
    use std::thread;

    use tidas_runtime::{CancellationToken, MemoryBudget};

    use super::*;
    use crate::{ExportFormat, SecretString, run_export};

    #[derive(Clone, Copy)]
    enum MockBehavior {
        MissingLciaMethods,
        PermissionDeniedOnFlows,
        MidStreamFailureOnProcesses(&'static str),
        LifeCycleModelGolden,
    }

    fn spawn_mock_pg(behavior: MockBehavior) -> (u16, thread::JoinHandle<()>) {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let port = listener.local_addr().unwrap().port();
        let handle = thread::spawn(move || {
            let (mut stream, _) = listener.accept().unwrap();
            serve_mock_pg(&mut stream, behavior);
        });
        (port, handle)
    }

    fn write_pg_message(stream: &mut TcpStream, tag: u8, payload: &[u8]) {
        let len = i32::try_from(payload.len() + 4).unwrap();
        let mut frame = Vec::with_capacity(5 + payload.len());
        frame.push(tag);
        frame.extend_from_slice(&len.to_be_bytes());
        frame.extend_from_slice(payload);
        if let Err(error) = stream.write_all(&frame) {
            assert!(
                matches!(
                    error.kind(),
                    std::io::ErrorKind::BrokenPipe
                        | std::io::ErrorKind::ConnectionReset
                        | std::io::ErrorKind::ConnectionAborted
                ),
                "unexpected mock pg write error: {error}"
            );
        }
    }

    fn write_error_response(stream: &mut TcpStream, sqlstate: &str, message: &str) {
        let mut payload = Vec::new();
        payload.push(b'S');
        payload.extend_from_slice(b"ERROR\0");
        payload.push(b'C');
        payload.extend_from_slice(sqlstate.as_bytes());
        payload.push(0);
        payload.push(b'M');
        payload.extend_from_slice(message.as_bytes());
        payload.push(0);
        payload.push(0);
        write_pg_message(stream, b'E', &payload);
    }

    fn write_row_description(stream: &mut TcpStream, columns: &[(&str, i32)]) {
        let mut payload = Vec::new();
        payload.extend_from_slice(&i16::try_from(columns.len()).unwrap().to_be_bytes());
        for (name, oid) in columns {
            payload.extend_from_slice(name.as_bytes());
            payload.push(0);
            payload.extend_from_slice(&0_i32.to_be_bytes()); // table oid
            payload.extend_from_slice(&0_i16.to_be_bytes()); // attr num
            payload.extend_from_slice(&oid.to_be_bytes()); // type oid
            payload.extend_from_slice(&(-1_i16).to_be_bytes()); // type size
            payload.extend_from_slice(&(-1_i32).to_be_bytes()); // type mod
            payload.extend_from_slice(&0_i16.to_be_bytes()); // text format
        }
        write_pg_message(stream, b'T', &payload);
    }

    fn write_data_row(stream: &mut TcpStream, values: &[&str]) {
        let mut payload = Vec::new();
        payload.extend_from_slice(&i16::try_from(values.len()).unwrap().to_be_bytes());
        for value in values {
            payload.extend_from_slice(&i32::try_from(value.len()).unwrap().to_be_bytes());
            payload.extend_from_slice(value.as_bytes());
        }
        write_pg_message(stream, b'D', &payload);
    }

    fn read_startup(stream: &mut TcpStream) {
        loop {
            let mut header = [0_u8; 8];
            stream.read_exact(&mut header).unwrap();
            let length =
                usize::try_from(i32::from_be_bytes(header[0..4].try_into().unwrap())).unwrap();
            let code = i32::from_be_bytes(header[4..8].try_into().unwrap());
            let mut rest = vec![0_u8; length - 8];
            stream.read_exact(&mut rest).unwrap();
            if code == 80_877_103 {
                // Decline SSLRequest so client falls back to plaintext.
                stream.write_all(b"N").unwrap();
                continue;
            }
            break;
        }
        write_pg_message(stream, b'R', &0_i32.to_be_bytes());
        write_pg_message(stream, b'Z', b"I");
    }

    #[allow(clippy::too_many_lines)]
    fn serve_mock_pg(stream: &mut TcpStream, behavior: MockBehavior) {
        read_startup(stream);
        let mut current_query = String::new();
        let mut in_error = false;
        loop {
            let mut tag = [0_u8; 1];
            if stream.read_exact(&mut tag).is_err() {
                break;
            }
            let mut len_bytes = [0_u8; 4];
            if stream.read_exact(&mut len_bytes).is_err() {
                break;
            }
            let length = usize::try_from(i32::from_be_bytes(len_bytes)).unwrap();
            let mut payload = vec![0_u8; length - 4];
            if stream.read_exact(&mut payload).is_err() {
                break;
            }
            match tag[0] {
                b'X' => break,
                b'Q' => {
                    write_pg_message(stream, b'C', b"OK\0");
                    write_pg_message(stream, b'Z', b"T");
                }
                b'P' => {
                    let mut parts = payload.split(|&byte| byte == 0);
                    let _stmt = parts.next();
                    current_query =
                        String::from_utf8_lossy(parts.next().unwrap_or_default()).into_owned();
                    match behavior {
                        MockBehavior::MissingLciaMethods
                            if current_query.contains("FROM lciamethods") =>
                        {
                            write_error_response(
                                stream,
                                "42P01",
                                "relation \"lciamethods\" does not exist",
                            );
                            in_error = true;
                        }
                        MockBehavior::PermissionDeniedOnFlows
                            if current_query.contains("FROM flows") =>
                        {
                            write_error_response(
                                stream,
                                "42501",
                                "permission denied for table flows",
                            );
                            in_error = true;
                        }
                        _ => write_pg_message(stream, b'1', &[]),
                    }
                }
                b'D' => {
                    if in_error {
                        continue;
                    }
                    if payload.first() == Some(&b'S') {
                        write_pg_message(stream, b't', &0_i16.to_be_bytes());
                    }
                    if current_query.contains("FROM ilcd") {
                        write_row_description(stream, &[("file_name", 25), ("json_ordered", 114)]);
                    } else {
                        write_row_description(
                            stream,
                            &[("id", 25), ("json_ordered", 114), ("version", 25)],
                        );
                    }
                }
                b'B' => {
                    if !in_error {
                        write_pg_message(stream, b'2', &[]);
                    }
                }
                b'E' => {
                    if in_error {
                        continue;
                    }
                    if current_query.contains("FROM contacts") {
                        if matches!(behavior, MockBehavior::LifeCycleModelGolden) {
                            write_data_row(
                                stream,
                                &[
                                    "66666666-6666-4666-8666-666666666666",
                                    r#"{"contactDataSet":{"contactInformation":{"dataSetInformation":{"common:UUID":"66666666-6666-4666-8666-666666666666"}}}}"#,
                                    "01.00.000",
                                ],
                            );
                            write_data_row(
                                stream,
                                &[
                                    "66666666-6666-4666-8666-666666666666",
                                    r#"{"contactDataSet":{"contactInformation":{"dataSetInformation":{"common:UUID":"66666666-6666-4666-8666-666666666666"}}}}"#,
                                    "01.00.001",
                                ],
                            );
                            write_pg_message(stream, b'C', b"SELECT 2\0");
                        } else {
                            write_data_row(
                                stream,
                                &[
                                    "11111111-1111-4111-8111-111111111111",
                                    r#"{"contactDataSet":{}}"#,
                                    "01.00.000",
                                ],
                            );
                            write_pg_message(stream, b'C', b"SELECT 1\0");
                        }
                    } else if matches!(behavior, MockBehavior::LifeCycleModelGolden)
                        && current_query.contains("FROM lifecyclemodels")
                    {
                        write_data_row(
                            stream,
                            &[
                                "11111111-1111-4111-8111-111111111111",
                                r##"{"lifeCycleModelDataSet":{"@xmlns":"http://eplca.jrc.ec.europa.eu/ILCD/LifeCycleModel/2017","@xmlns:common":"http://lca.jrc.it/ILCD/Common","@version":"1.1","lifeCycleModelInformation":{"dataSetInformation":{"common:UUID":"11111111-1111-4111-8111-111111111111","name":{"baseName":{"@xml:lang":"en","#text":"Golden model v0"}}},"quantitativeReference":{"referenceToReferenceProcess":0}},"administrativeInformation":{"publicationAndOwnership":{"common:dataSetVersion":"01.00.000","common:referenceToOwnershipOfDataSet":{"@type":"contact data set","@refObjectId":"66666666-6666-4666-8666-666666666666","@version":"01.00.000","@uri":"../contacts/66666666-6666-4666-8666-666666666666_01.00.000.xml"}}}}}"##,
                                "01.00.000",
                            ],
                        );
                        write_data_row(
                            stream,
                            &[
                                "11111111-1111-4111-8111-111111111111",
                                r##"{"lifeCycleModelDataSet":{"@xmlns":"http://eplca.jrc.ec.europa.eu/ILCD/LifeCycleModel/2017","@xmlns:common":"http://lca.jrc.it/ILCD/Common","@version":"1.1","lifeCycleModelInformation":{"dataSetInformation":{"common:UUID":"11111111-1111-4111-8111-111111111111","name":{"baseName":{"@xml:lang":"en","#text":"Golden model v1"}}},"quantitativeReference":{"referenceToReferenceProcess":0}},"administrativeInformation":{"publicationAndOwnership":{"common:dataSetVersion":"01.00.001","common:referenceToPrecedingDataSetVersion":{"@type":"life cycle model data set","@refObjectId":"11111111-1111-4111-8111-111111111111","@version":"01.00.000","@uri":"../lifecyclemodels/11111111-1111-4111-8111-111111111111_01.00.000.xml"},"common:referenceToOwnershipOfDataSet":{"@type":"contact data set","@refObjectId":"66666666-6666-4666-8666-666666666666","@version":"01.00.000","@uri":"../contacts/66666666-6666-4666-8666-666666666666_01.00.000.xml"}}}}}"##,
                                "01.00.001",
                            ],
                        );
                        write_pg_message(stream, b'C', b"SELECT 2\0");
                    } else if let MockBehavior::MidStreamFailureOnProcesses(sqlstate) = behavior
                        && current_query.contains("FROM processes")
                    {
                        write_data_row(
                            stream,
                            &[
                                "22222222-2222-4222-8222-222222222222",
                                r#"{"processDataSet":{}}"#,
                                "01.00.000",
                            ],
                        );
                        write_error_response(stream, sqlstate, "mid-stream query failure");
                        in_error = true;
                    } else {
                        write_pg_message(stream, b'C', b"SELECT 0\0");
                    }
                }
                b'C' => {
                    if !in_error {
                        write_pg_message(stream, b'3', &[]);
                    }
                }
                b'S' => {
                    in_error = false;
                    write_pg_message(stream, b'Z', b"T");
                }
                _ => {}
            }
        }
    }

    fn export_request(port: u16, output_zip: PathBuf) -> ExportRequest {
        let mut request = ExportRequest::new(
            SecretString::new(format!(
                "postgresql://postgres@127.0.0.1:{port}/test?sslmode=disable"
            )),
            output_zip,
            ExportFormat::Tidas,
            CancellationToken::default(),
            MemoryBudget::new(16 * 1024 * 1024),
            4,
        );
        request.skip_external_documents = true;
        request
    }

    #[test]
    fn only_undefined_table_with_zero_emitted_rows_is_skippable() {
        assert!(should_skip_missing_category(
            Some(&SqlState::UNDEFINED_TABLE),
            0
        ));
        assert!(!should_skip_missing_category(
            Some(&SqlState::UNDEFINED_TABLE),
            1
        ));
        assert!(!should_skip_missing_category(
            Some(&SqlState::INSUFFICIENT_PRIVILEGE),
            0
        ));
        assert!(!should_skip_missing_category(
            Some(&SqlState::QUERY_CANCELED),
            0
        ));
        assert!(!should_skip_missing_category(None, 0));
    }

    #[test]
    fn missing_category_table_42p01_skips_with_warning_and_publishes_zip() {
        let directory = tempfile::tempdir().unwrap();
        let output = directory.path().join("snapshot.zip");
        let (port, handle) = spawn_mock_pg(MockBehavior::MissingLciaMethods);
        let report = run_export(&export_request(port, output.clone())).unwrap();
        handle.join().unwrap();
        assert_eq!(report.category_record_count, 1);
        assert!(
            report
                .warnings
                .iter()
                .any(|message| message.contains("'lciamethods'") && message.contains("42P01")),
            "warnings: {:?}",
            report.warnings
        );
        assert!(output.is_file());
    }

    #[test]
    fn non_undefined_table_database_error_fails_without_overwriting_output() {
        let directory = tempfile::tempdir().unwrap();
        let output = directory.path().join("snapshot.zip");
        fs::write(&output, b"existing valid archive").unwrap();
        let (port, handle) = spawn_mock_pg(MockBehavior::PermissionDeniedOnFlows);
        let error = run_export(&export_request(port, output.clone())).unwrap_err();
        handle.join().unwrap();
        assert!(matches!(error, ExportError::Database(_)), "got {error:?}");
        assert_eq!(fs::read(&output).unwrap(), b"existing valid archive");
    }

    #[test]
    fn mid_stream_database_error_after_emitting_rows_never_publishes_partial_zip() {
        for sqlstate in ["57014", "42P01"] {
            let directory = tempfile::tempdir().unwrap();
            let output = directory.path().join("snapshot.zip");
            fs::write(&output, b"existing valid archive").unwrap();
            let (port, handle) = spawn_mock_pg(MockBehavior::MidStreamFailureOnProcesses(sqlstate));
            let error = run_export(&export_request(port, output.clone())).unwrap_err();
            handle.join().unwrap();
            assert!(matches!(error, ExportError::Database(_)), "got {error:?}");
            assert_eq!(fs::read(&output).unwrap(), b"existing valid archive");
        }
    }

    #[test]
    fn lifecycle_model_exact_casing_exports_and_roundtrips_deterministically() {
        let directory = tempfile::tempdir().unwrap();
        let tidas_zip_a = directory.path().join("tidas-a.zip");
        let tidas_zip_b = directory.path().join("tidas-b.zip");
        let (port_a, handle_a) = spawn_mock_pg(MockBehavior::LifeCycleModelGolden);
        let report_a = run_export(&export_request(port_a, tidas_zip_a.clone())).unwrap();
        handle_a.join().unwrap();
        let (port_b, handle_b) = spawn_mock_pg(MockBehavior::LifeCycleModelGolden);
        let report_b = run_export(&export_request(port_b, tidas_zip_b)).unwrap();
        handle_b.join().unwrap();

        assert_eq!(report_a.archive_sha256, report_b.archive_sha256);
        let normalization = report_a.version_normalization.as_ref().unwrap();
        assert_eq!(normalization.duplicate_dataset_count, 2);
        assert_eq!(normalization.removed_records, 2);
        assert_eq!(normalization.updated_references, 1);
        assert_eq!(normalization.removed_preceding_references, 1);

        let mut tidas_archive =
            zip::ZipArchive::new(fs::File::open(&tidas_zip_a).unwrap()).unwrap();
        assert!(
            tidas_archive
                .by_name("lifecyclemodels/11111111-1111-4111-8111-111111111111_01.00.000.json")
                .is_err()
        );
        let mut model_json_bytes = Vec::new();
        tidas_archive
            .by_name("lifecyclemodels/11111111-1111-4111-8111-111111111111_01.00.001.json")
            .unwrap()
            .read_to_end(&mut model_json_bytes)
            .unwrap();
        let exported_json: Value = serde_json::from_slice(&model_json_bytes).unwrap();
        assert!(exported_json.get("lifeCycleModelDataSet").is_some());
        assert!(exported_json.get("lifecycleModelDataSet").is_none());
        assert_eq!(
            exported_json.pointer(
                "/lifeCycleModelDataSet/administrativeInformation/publicationAndOwnership/common:referenceToOwnershipOfDataSet/@version"
            ),
            Some(&serde_json::json!("01.00.001"))
        );
        assert!(
            exported_json
                .pointer(
                    "/lifeCycleModelDataSet/administrativeInformation/publicationAndOwnership/common:referenceToPrecedingDataSetVersion"
                )
                .is_none()
        );

        // Export the same mock DB in ILCD XML format and verify round-trip back to JSON.
        let ilcd_zip = directory.path().join("ilcd.zip");
        let (port_ilcd, handle_ilcd) = spawn_mock_pg(MockBehavior::LifeCycleModelGolden);
        let mut ilcd_req = export_request(port_ilcd, ilcd_zip.clone());
        ilcd_req.format = ExportFormat::Ilcd;
        run_export(&ilcd_req).unwrap();
        handle_ilcd.join().unwrap();

        let mut ilcd_archive = zip::ZipArchive::new(fs::File::open(&ilcd_zip).unwrap()).unwrap();
        let mut model_xml_bytes = Vec::new();
        ilcd_archive
            .by_name("lifecyclemodels/11111111-1111-4111-8111-111111111111_01.00.001.xml")
            .unwrap()
            .read_to_end(&mut model_xml_bytes)
            .unwrap();
        let xml_text = String::from_utf8(model_xml_bytes.clone()).unwrap();
        assert!(xml_text.contains("<lifeCycleModelDataSet "));
        assert!(xml_text.contains("<lifeCycleModelInformation>"));

        let reparsed_bytes =
            tidas_conversion::convert_xml_to_json(&model_xml_bytes, &CancellationToken::default())
                .unwrap();
        let reparsed: Value = serde_json::from_slice(&reparsed_bytes).unwrap();
        assert!(reparsed.get("lifeCycleModelDataSet").is_some());
        assert_eq!(
            reparsed.pointer(
                "/lifeCycleModelDataSet/lifeCycleModelInformation/dataSetInformation/name/baseName/#text"
            ),
            Some(&serde_json::json!("Golden model v1"))
        );
        assert_eq!(
            reparsed.pointer(
                "/lifeCycleModelDataSet/lifeCycleModelInformation/quantitativeReference/referenceToReferenceProcess"
            ),
            Some(&serde_json::json!("0"))
        );
    }

    #[test]
    fn stalled_database_connection_enforces_network_timeout_and_cancellation() {
        let dir = tempfile::tempdir().unwrap();

        // 1. Stalled TCP connection triggers DatabaseTimeout.
        let timeout_listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let timeout_port = timeout_listener.local_addr().unwrap().port();
        let timeout_server = thread::spawn(move || {
            let (_stream, _) = timeout_listener.accept().unwrap();
            thread::sleep(Duration::from_millis(250));
        });
        let mut req = export_request(timeout_port, dir.path().join("timeout.zip"));
        req.network_timeout = Duration::from_millis(80);
        let err = run_export(&req).unwrap_err();
        let _ = timeout_server.join();
        assert!(matches!(err, ExportError::DatabaseTimeout), "{err:?}");

        // 2. Cancellation aborts a stalled socket once accepted.
        let cancel_listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let cancel_port = cancel_listener.local_addr().unwrap().port();
        let cancellation = CancellationToken::default();
        let cancel_clone = cancellation.clone();
        let cancel_server = thread::spawn(move || {
            let (_stream, _) = cancel_listener.accept().unwrap();
            cancel_clone.cancel();
            thread::sleep(Duration::from_millis(250));
        });
        let mut cancel_req = export_request(cancel_port, dir.path().join("cancel.zip"));
        cancel_req.cancellation = cancellation;
        cancel_req.network_timeout = Duration::from_secs(5);
        let err = run_export(&cancel_req).unwrap_err();
        let _ = cancel_server.join();
        assert!(
            matches!(
                err,
                ExportError::Runtime(tidas_runtime::RuntimeError::Cancelled)
            ),
            "{err:?}"
        );
    }
}

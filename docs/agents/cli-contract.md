---
title: Unified tidas CLI Contract
docType: contract
scope: repo
status: active
authoritative: true
owner: tidas-tools
language: en
whenToUse:
  - when adding or changing a tidas command, global option, output mode, exit class, or completion script
  - when a downstream system parses tidas JSON or invokes the executable
  - when deciding whether a behavior belongs in the CLI adapter or a reusable domain crate
whenToUpdate:
  - when the public command tree, invocation context, configuration precedence, output channels, or runtime controls change
checkPaths:
  - assets/spec/**
  - docs/agents/cli-contract.md
  - Cargo.toml
  - Cargo.lock
  - rust-toolchain.toml
  - crates/tidas-cli/**
  - crates/tidas-conversion/**
  - crates/tidas-import/**
  - crates/tidas-export/**
  - crates/tidas-release/**
  - crates/tidas-contracts/**
  - crates/tidas-runtime/**
  - contracts/**
  - README.md
  - README_CN.md
lastReviewedAt: 2027-01-02
lastReviewedCommit: 7b53f5e2947e608fe15f09c10ca9cf27b2873ed5
lastReviewedNote: "Issue #377: Documented validate --protocol document-analysis.v1 (file or '-' stdin bounded by --memory-budget-mib) while keeping the seven top-level commands and --describe handshake unchanged."
related:
  - ../../AGENTS.md
  - ../../.docpact/config.yaml
  - ./repo-architecture.md
  - ./repo-validation.md
  - ../../contracts/operation-report.v1.schema.json
  - ../../contracts/export-report.v1.schema.json
  - ../../contracts/release-report.v1.schema.json
---

# Unified `tidas` CLI Contract

## Product surface

The product ships one executable, `tidas`, with exactly seven top-level
commands:

- `convert`
- `import`
- `export`
- `validate`
- `release`
- `ruleset`
- `version`

Shell completion generation is a global action, not an eighth command:

```bash
tidas --completion bash > tidas.bash
```

The crates.io package name is also `tidas`; `cargo install tidas` installs this
single executable. The source-install channel does not add another command or
legacy alias.

Pre-cutover executable names are not aliases. All seven commands dispatch
directly to Rust domain crates. `unavailable` (69) remains a
reserved stable exit class for a known future Rust capability that is exposed
before implementation.

The repository also builds one internal, unpublished binary,
`tidas-asset-lock`, for executable-asset and public-specification maintenance.
It is not part of the product surface: the published `tidas` executable and its
seven commands are unaffected by it. Its `check`/`write` actions own the paired
schema lock and the complete executable-asset byte lock; `spec-pin-env` renders
the canonical candidate identity for CI environment-file consumption;
`spec-check` proves the
generated public-specification copy still matches its pinned candidate without
writing anything; and `spec-import` replaces exactly that public subset from a
qualified candidate archive supplied explicitly with `--archive`. No action
downloads a candidate from a mutable branch, and none of them is reachable
through `tidas`.

## Adapter boundary

Package `tidas` under `crates/tidas-cli` owns parsing, configuration selection, invocation context,
process cancellation wiring, output routing, help, and completions. It does
not own conversion, import, export, validation, release, or ruleset domain
logic. Functional commands receive a cancellation token, an explicit memory
budget, a bounded queue capacity, and typed inputs before calling reusable
domain crates.

## Configuration precedence

The deterministic precedence order is:

1. explicit command-line option
2. matching `TIDAS_*` environment variable
3. documented built-in default

The runtime never searches the current directory or a home directory for an
implicit configuration file. `--config <PATH>` overrides `TIDAS_CONFIG`, and
configuration selection is recorded in `tidas.invocation-context.v1`. Because
configuration file loading is not yet implemented, supplying `--config` or
`TIDAS_CONFIG` fails explicitly with `unavailable` (69,
`config_file_unsupported`) rather than silently ignoring the path.

`--log-level <LEVEL>` / `TIDAS_LOG` filters structured `tidas <level>:`
diagnostics on stderr without contaminating stdout (`error` allows only fatal
unreportable process errors; `warn`, the default, adds process warnings such as
ignored ambient `TIDAS_S3_*` variables under `--skip-external-docs` while
keeping ordinary command runs silent on stderr; `info`, `debug`, and `trace`
emit command lifecycle and runtime diagnostics on stderr).

| Option | Environment | Default |
| --- | --- | --- |
| `--config <PATH>` | `TIDAS_CONFIG` | none (fails with exit 69 if set) |
| `--log-level <LEVEL>` | `TIDAS_LOG` | `warn` |
| `--progress <MODE>` | `TIDAS_PROGRESS` | `auto` |
| `--memory-budget-mib <MIB>` | `TIDAS_MEMORY_BUDGET_MIB` | `512` |
| `--queue-capacity <COUNT>` | `TIDAS_QUEUE_CAPACITY` | `256` |

Export additionally uses:

| Option | Environment | Default |
| --- | --- | --- |
| Database URL | `TIDAS_DATABASE_URL` | required |
| `--external-docs-bucket <BUCKET>` | `TIDAS_S3_BUCKET` | none |
| `--s3-region <REGION>` | `TIDAS_S3_REGION` | `us-east-1` |
| `--s3-endpoint <URL>` | `TIDAS_S3_ENDPOINT` | none |
| `--s3-prefix <PREFIX>` | `TIDAS_S3_PREFIX` | none |

`--skip-external-docs` conflicts only with explicit CLI S3 options
(`--external-docs-bucket`, `--s3-endpoint`, `--s3-prefix`). Ambient
`TIDAS_S3_*` environment variables are ignored cleanly when
`--skip-external-docs` is passed, with a `warn`-level stderr note.

Database and object-storage secrets are environment-only. The S3 access key,
secret key, and optional session token use `TIDAS_S3_ACCESS_KEY_ID`,
`TIDAS_S3_SECRET_ACCESS_KEY`, and `TIDAS_S3_SESSION_TOKEN`. Their values are
never serialized or included in diagnostics.

Zero memory budgets and queue capacities are usage errors.

## Streams and files

- stdin is used only when a future functional command explicitly receives `-`
  in a documented input option; it is never selected implicitly.
- stdout contains exactly one human report, one canonical JSON report, or one
  completion script.
- logs, progress, diagnostics outside a completed report, and file-write
  confirmations use stderr.
- `--report <PATH>` writes the complete report to a temporary sibling and then
  renames it into place; stdout remains empty.
- command-owned large artifacts use command-specific `--output` options,
  so the global report path intentionally uses `--report`.
- JSON mode never mixes logs, banners, or progress with stdout.

`--progress auto` enables progress only for human output attached to a terminal.
Native conversion and package/batch validation emit bounded start, periodic
file/document counts, and completion updates on stderr. `--progress always`
enables the same updates in JSON mode without contaminating stdout;
`--progress never` disables them.

## Machine contracts

`tidas.operation-report.v1` is the F3 envelope for every completed command
dispatch. Its optional `invocation` member is
`tidas.invocation-context.v1` and records:

- configuration source and selected path
- log and progress policy
- resolved progress enablement
- memory budget in bytes
- bounded queue capacity
- explicit-path-or-dash input policy
- report and diagnostic destinations

The report envelope, command names, diagnostics, artifacts, completeness, and
exit classes are F3 versioned contracts. The ordered `summary` object remains
an F2 extension point while individual domain slices are still discovering
their stable projections. Fields may be added compatibly; removal or semantic
change requires a new schema version.

Canonical JSON is UTF-8, LF-terminated, deterministic for identical inputs,
and contains no implicit timestamps, locale values, or unordered collections.

## Native conversion surface

Bidirectional package conversion uses:

```bash
tidas convert <INPUT_DIR> --output <OUTPUT_DIR> --to ilcd --format json
tidas convert <INPUT_DIR> --output <OUTPUT_DIR> --to tidas --format json
```

The command never infers direction. It mirrors input under `OUTPUT_DIR/data`,
copies non-domain package metadata, materializes the locked target assets, and
publishes the whole directory atomically. TIDAS-to-ILCD conversion orders known
dataset members from the locked TIDAS schema catalog before XML serialization;
source JSON object member order therefore cannot change XSD validity. Symlinks,
malformed JSON/XML, multiple unknown roots, XML 1.0-invalid text, and malformed
envelope sidecars are data issues; nested output is a usage error; missing
paths and commit failures use the I/O class; cancellation uses 130.

The operation report summary contains one `conversion` member conforming to
`tidas.conversion-report.v1`. Its artifact is the output directory with total
bytes and a cross-platform tree SHA-256. A deterministic
`.tidas-envelope.json` sidecar preserves top-level TIDAS extension fields that
cannot appear beside the single eILCD XML root; reverse conversion consumes
and merges it. `.tidas-recovery.json` preserves source fragments changed by the
semantic eILCD projection; reverse conversion applies it and verifies the
source semantic hash. The report next action gives the exact `tidas validate
OUTPUT/data --input-format ...` command.

For legacy Process input, the eILCD schema has no count attribute on
`exchanges`. Keep the recovery file alongside the XML to restore the
original `/processDataSet/exchanges/@numberOfExchanges` value and JSON
type. The converter does not compute a new count from the list.

LifecycleModel general comments use the official target's single-element
cardinality. Multiple languages become one `xml:lang="mul"` comment containing
language-labeled text blocks; no translation is silently dropped or tagged as
English. The existing recovery sidecar retains original language tags, text,
fragment boundaries and ordering for reverse conversion. Single-language
comments and Process comments keep their existing projection. This does not
change canonical TIDAS content or permit skipping XSD or round-trip validation.

Process reverse conversion restores numeric `common:referenceYear` and
optional `common:dataSetValidUntil`, plus a present empty
`LCIMethodAndAllocation` as an object. It applies these schema-defined types
after any recovery-sidecar hash check, including for packages without a
recovery sidecar; forward conversion does not create type-only restoration
entries that could mask edits to those XML fields. The conversion report and
semantic hash are distinct from native validation of the reversed TIDAS
package; use the reported validation action.

When converting eILCD Flows to TIDAS, a single elementary category or a
single class in a classification system becomes a one-element JSON array.
This applies with or without a recovery sidecar. Any sidecar is verified
before restoring the array, and existing member order is preserved.

## Native import surface

External-format import uses:

```bash
tidas import <INPUT> --output <OUTPUT_DIR> --format json
tidas import <INPUT> --output <OUTPUT_DIR> \
  --from-format openlca-jsonld --target tidas --format json
tidas import <INPUT> --output <OUTPUT_DIR> \
  --from-format ecospold1 --target both \
  --write-mapping --format json
```

`tidas import --help` and malformed `tidas import` CLI invocations (stderr, exit 64) print concrete `--from-format`, `--target`, and `--format` usage examples so package targets are not confused with the global CLI `--format` flag.

Supported `--from-format` values are `ecospold1`, `ecospold2`, `simapro-csv`,
`openlca-jsonld`, `openlca-process-xlsx`, and `ilcd`. Without that option,
bounded signature detection selects the format or returns a data issue for
unsupported/ambiguous input. `.zolca` is explicitly rejected. `--target`
defaults to `tidas`; `ilcd` and `both` request the validated ILCD bridge.
Per-process dependency bundles are written by default and
`--no-process-bundles` disables them. `--write-mapping` enables deterministic
`mapping.csv.gz`; `--max-entry-mib` limits each source entry.

Process import preserves a supported explicit annual quantity and its original unit
and qualifying text, including reported zero. It never infers the unit or period
from the reference product or the dataset year. Absent, undated or unsupported
observations produce `annualSupplyOrProductionVolume: []` and an
`annual_supply_evidence_gap` note in `issues.jsonl`, even without
`--write-mapping`. The original EcoSpold observation remains in the source trace.
The optional mapping distinguishes a populated text field from an empty array
requiring review. A successful structural import cannot establish production
weights, market coverage or authoring readiness.

Flow import preflight runs before package publication. Elementary Flow names
may contain only source-backed `baseName`; Product, Waste, and Other Flow names
must also have source-backed `treatmentStandardsRoutes` and
`mixAndLocationTypes`. Missing or placeholder facts return a data issue naming
the source object and canonical field, and no output directory is published.
Deterministic elementary taxonomy normalization covers FEDEFL, openLCA,
prefix-wrapped ILCD/extension, and ecoinvent compartments across air, water,
soil, resource, land-use, and other elementary paths; unrecognized paths
carrying explicit non-air medium indicators (such as water, marine, coastal,
estuary, soil, ground, subsoil, mineral, fossil, resource, or land cues) fail
closed during preflight without publishing an output directory, while empty or
compartment-unspecified paths retain the documented air-unspecified fallback
and add `elementary_taxonomy_fallback` to `issues.jsonl`. OpenLCA JSON-LD
import normalizes `isAvoidedProduct = true` exchanges onto canonical signed
avoided-burden semantics (negative `Input` for Product/Other flows, negative
`Output` for Waste flows, with negated/swapped bounds) and normalizes
direction-flipped `Emissions` (`isInput = true`) and `Resources`
(`isInput = false`) elementary exchanges onto canonical ILCD/EF directions with
negated amounts while leaving `Land use` and `Other` unchanged; both emit
bounded summary warnings in `issues.jsonl`, and direct Process writes enforce
the same avoided-burden semantics using store-backed flow types while avoiding
avoided exchanges as fallback quantitative references. EcoSpold1 and EcoSpold2 exchanges with `outputGroup="0"` set
`isQuantitativeReference: true` so the Process writer binds the exact reference
flow instead of falling back to an earlier exchange, and EcoSpold1
`referenceFunction` amount/unit disagreements emit
`ecospold_reference_function_mismatch`. Missing or unparseable EcoSpold
exchange amounts emit `missing_exchange_amount` and mark `amountMissing: true`
with `Unknown derivation` (and placeholder mapping rows) rather than silently
fabricating zero. EcoSpold1 extracts `dataset/@number` and
`dataSetInformation/@type` (`1` -> `Unit process, single operation`, `2` ->
`LCI result`, `3` -> `Partly terminated system`, `5` -> `Unit process, black
box`), records verified cross-dataset `sourceProviderDatasetNumber` links only
for unique flow-compatible (and unit/dimension-compatible on name fallback)
providers, parses `<flowData><allocation>` entries
into normalized TIDAS `allocations` (emitting `invalid_ecospold_allocation` for
malformed or unmatched references), accepts BAFU singular `Emission to
air`/`water`/`soil` (matching non-urban/low-population/high-stack air
subcompartments before urban air), `Waste`/`Waste / ecopoints 97`/`Waste to ...`, and
`Immaterial emission(s)` compartments plus long BAFU locations, expands SI unit
canonicalization (`t`/`tonne`/`Mg`/`g`/`mg` -> `kg`, `l`/`L`/`dm3` -> `m3`,
`km`/`cm`/`mm` -> `m`, `Bq`/`MBq` -> `kBq`, `kWh`/`MWh`/`Wh`/`GJ`/`kJ` -> `MJ`,
`Nm3` -> `m3`, `unit`/`item`/`piece` -> `p`, preserving general `m2a`, `m2*a`,
`tkm`, and `pkm` while matched EF 3.1 land-occupation crosswalk flows normalize
`m2a` -> `m2*a`) with exact amount/bound and normal-distribution `2*SD` rescaling
while leaving dimensionless log-normal dispersion unchanged, preserves merged
flow metadata across datasets, excludes drifting `category`/`subCategory`
labels from generated technosphere UUIDv5 flow seeds, and applies the versioned
`bafu-ecospold1-ef31.v2` elementary-flow crosswalk to verified canonical EF 3.1
UUIDs and reference units (including extended halogenated GHG, organic/inorganic
pollutant, biosphere CO2 uptake, industrial soil, mineral/element resource, and
land-use entries) while emitting `crosswalk_identifier_conflict` when
recognized name and CAS identifiers disagree and `unmapped_elementary_flow`
warnings for unmapped EcoSpold1 elementary flows.

The operation report summary contains one `import` member conforming to
`tidas.import-execution-report.v1`. Artifacts carry directory/file hashes and
byte counts, and next actions give exact native `tidas validate` commands for
the published targets. Source data findings, malformed input, and `.zolca`
return `data-issues`; nested output and invalid limits are usage errors;
required path/publication failures use I/O; cancellation uses 130.
`--fail-on-warning` converts an otherwise successful import with warnings to
`data-issues` without discarding the published, validated artifacts.

Adapters write to a disk-backed canonical store; exchanges and issues stream
to bounded spools. Requested TIDAS/ILCD outputs, process bundles, mapping CSV,
and reports are assembled in a sibling staging directory and become visible
only through one atomic commit.
An ILCD Process using `Other parameter`, `Functional unit`, or
`Production period` as its quantitative reference keeps that type and its multilingual
`functionalUnitOrOther` text. Import must not choose a pollutant output as a
reference Flow or add `Unit process, single operation` when the source omits
the process type. The exact pinned public Process schema admits these
source-valid fields, and eILCD conversion retains the Process information
reference while omitting a TIDAS-specific exchange-level flag.
ILCD Process and Source names, comments, applicability, use advice, citation
and source caveats retain their source languages in the generated package.
Process `referenceToDataSource` points to the imported Source with its exact
UUID and version; the original ILCD URI remains in trace evidence. Exchange
IDs and derivation comments remain reviewable across both generated formats.
If a referenced Source is absent or its explicit version differs from the
imported Source, import fails without publishing a generic substitute.
The same refusal applies when a package-local Source URI points to a different
file than its `refObjectId`, or when a non-flow quantitative reference has no
declared type. Import records the latter as
`ambiguous_ilcd_quantitative_reference` instead of guessing from the first
output. The importer regression checks review-critical fields through actual
eILCD-to-TIDAS reverse conversion. Full independent validation of the reversed
TIDAS package is separately tracked in Toolkit #224; normalized semantic
round-trip success alone does not establish that stronger claim.

## Native export surface

Database export uses:

```bash
TIDAS_DATABASE_URL='postgresql://…' \
  tidas export --output <PACKAGE.zip> --skip-external-docs --format json

TIDAS_DATABASE_URL='postgresql://…' \
TIDAS_S3_ACCESS_KEY_ID='…' \
TIDAS_S3_SECRET_ACCESS_KEY='…' \
  tidas export --output <PACKAGE.zip> \
  --external-docs-bucket <BUCKET> --s3-endpoint <URL> --format json
```

`--target tidas` is the default; `--target ilcd` serializes database JSON as
eILCD XML. The database is read through one repeatable-read, read-only
snapshot. Only `state_code = 100` category records are exported. TIDAS output
keeps the lexicographically latest fixed-width version per dataset, rewrites
versioned references to that winner, and removes preceding-version references
when multiple exported versions exist.

The database producer and serializer communicate through the global bounded
queue. Object bodies stream chunk by chunk under the shared memory budget.
Object keys and database-derived paths must remain safe relative paths.
Members are sorted and carry fixed ZIP timestamps, compression, and Unix mode
metadata. Publication uses a sibling temporary file and rollback-capable
atomic replacement.

The operation report summary contains one `export` member conforming to
`tidas.export-report.v1`, including record/document counts, normalization
counts, archive bytes/hash, and peak accounted memory. Omitting storage
configuration or using `--skip-external-docs` completes successfully with an
`external_documents_skipped` diagnostic. Missing storage credentials are
usage errors; unsafe source data is `data-issues`; database, storage, ZIP, and
publication failures use I/O; cancellation uses 130.

## Native release surface

Release control uses native subcommands under the single product executable:

```bash
tidas release build-packages \
  --tidas-dir <CANONICAL_DIR> \
  --dataset-index <CANONICAL_INDEX.json> \
  --output-dir <RELEASE_DIR> \
  [--profile result-process-full-closure.v1] \
  [--issue-spool <ISSUES.ndjson>] \
  --format json

tidas release validate-closure \
  --input-dir <CANONICAL_DIR> \
  --dataset-index <CANONICAL_INDEX.json> \
  --profile unit-process-full-closure.v1 \
  --format json

tidas release convert-ilcd --input-dir <CANONICAL_DIR> \
  --output-dir <ILCD_DIR> --format json
tidas release validate-tidas --input-dir <CANONICAL_DIR> --format json
tidas release validate-ilcd --input-dir <ILCD_DIR> --format json
tidas release semantic-roundtrip \
  --tidas-dir <CANONICAL_DIR> --ilcd-dir <ILCD_DIR> --format json
```

The domain consumes a finalized
`tiangong.release.canonical-dataset-index.v1`; it does not assign UUIDs or
versions. Exact references require UUID and version. The default paired profiles
are `unit-process-full-closure.v1` and
`standalone-lifecyclemodel-result-full-closure.v1`, and the standalone closure
must contain the complete unit closure.

Explicit `--profile result-process-full-closure.v1` selects only exact Result
Process roots and their genuine transitive dependencies. Every selected Result
root must be a Process of type `LCI result`; index role labels cannot promote a
Unit Process. It does not create Model/Unit roots or demand an unrelated Unit
closure. The complete supplied input still passes the same validation,
conversion and round-trip gates. This profile writes exactly two ZIPs (TIDAS
and ILCD), using its profile ID in archive names. The default build and its four
archives remain unchanged. `validate-closure` also accepts the new profile.

Exact closure follows references required to interpret the packaged datasets.
`referenceToPrecedingDataSetVersion` is retained in the dataset as lineage
metadata, but it does not pull historical dataset versions into package
closure and is not included in the closure report's `reference_count`.
Functional and support references remain fail-closed when their exact target
UUID and version are absent.

`build-packages` is the end-to-end product action. Before any output becomes
visible it runs native TIDAS validation, exact closure, schema-ordered eILCD
derivation, native eILCD validation, normalized semantic round-trip, and the
profile-containment proof. Success atomically replaces `RELEASE_DIR` with
exactly four stored ZIPs: TIDAS and eILCD for each profile. Members are sorted
and use the DOS epoch timestamp and Unix `0644` mode. Failure or cancellation
preserves an existing output directory.

When `--issue-spool` is supplied, validation writes its complete deterministic
issue stream to that NDJSON path. A failing build retains the spool and reports
it in `artifacts` with `media_type: application/x-ndjson`, `sha256`, and
`bytes`; the failure summary carries the validation counts and spool summary.
The path must not already exist, and a successful build removes the spool so
only failure evidence is retained.

The operation summary contains one `release` member conforming to
`tidas.release-report.v1` for existing operations, or `tidas.release-report.v2`
for Result-only build/closure. The v1 schema's two profiles/four-package counts
are unchanged; v2 binds one Result-only profile/two packages. `tidas version`
retains `release_report_schema` for v1 and adds `release_report_schemas` and
`release_build_profiles` for explicit consumer capability admission. Full result sets are represented by deterministic
counts and hashes; inline closure keys and mismatches are capped at 256 and
carry explicit truncation flags. Package artifacts include final paths,
media type, bytes, member counts, and SHA-256 values. Malformed indexes,
hash drift, missing exact references, validation findings, and round-trip
mismatches use `data-issues`; any output/input path overlap is usage; path,
publication, and ZIP failures use I/O; cancellation uses 130.

## Native validation and ruleset surfaces

The first production domain path is:

```bash
tidas validate <PACKAGE_DIR> \
  --input-format tidas-json \
  --issues <ISSUES.jsonl> \
  --format json
```

`--input-format` is `tidas-json` by default; `ilcd-xml` selects native
namespace-aware XSD validation. Default TIDAS package validation means native
TIDAS schema and semantic validation plus actual eILCD projection, target XSD
validation, and source-semantic recovery. Therefore success guarantees that
the same input is convertible to XSD-valid eILCD without losing TIDAS-only
information. `--schema-only` runs only the native TIDAS checks and must be
reported as diagnostic evidence, not as complete validity. `--issues` is optional. When present, every complete issue is written
in deterministic order to an atomically persisted
`tidas.validation-issue-event.v1` JSONL artifact. Without it, issues are
counted and discarded after validation so report memory remains bounded.
The same atomic persistence applies to document-batch `--events`. On Windows,
normal deep task paths containing spaces or Unicode must produce the same
issue/event bytes and exit class as a short path; the report names the
caller-supplied path. A failed persist remains an I/O failure and never
becomes a data finding or a success.

The complete TIDAS operation report contains `validation`,
`eilcd_projection`, `eilcd_projection_validation`, and `semantic_roundtrip`
members. The weaker schema-only and direct ILCD modes contain `validation`.
Data issues produce `completed-with-issues`
and exit 2. Missing input/spool paths use the I/O exit class; cancellation uses
130. The summary records category/document/issue counts, the locked asset
fingerprint, accounted peak memory, and the optional spool count/bytes/hash.

Worker-facing document batches use:

```bash
tidas validate <BATCH_DIR> \
  --protocol document-validation-batch.v1 \
  --input-manifest <MANIFEST.jsonl> \
  --events <EVENTS.jsonl> \
  --format json
```

The manifest is fully preflighted before evidence is emitted. Data findings
are a successful protocol run (exit 0) whose final event proves counts,
logical issue-stream hash, and validation fingerprints. Unsafe paths,
symlinks, missing files, hash drift, or malformed protocol input fail without
a final event. `tidas validate --describe --format json` returns the supported
protocol/profile and engine/asset handshake.

Single-spawn JSON document analysis uses:

```bash
tidas validate <REQUEST_JSON_OR_DASH> \
  --protocol document-analysis.v1 \
  --format json
```

`<REQUEST_JSON_OR_DASH>` may be a file path or `-` for stdin; input size is
bounded by `--memory-budget-mib`. The protocol does not accept
`--input-manifest`, `--events`, `--issues`, `--schema-only`, or non-JSON
`--input-format` (usage exit 64). On success (exit 0), `summary.analysis`
contains the deterministic `document-analysis.v1` response for
`validate_schema`, `process_semantics`, `process_flow_references`,
`inventory_triage` (`normalized`, `tidas`, `apply`), `contract_pack`, or
`validate_document_bundle`. Malformed JSON or invalid analysis requests return
`data-issues` (exit 2); missing or unreadable input files return `io` (exit
74). The seven top-level commands and `tidas validate --describe` contract
remain unchanged.

Schema issue diagnostics never serialize the complete rejected JSON instance.
Their human message is capped at 16 KiB and uses an instance placeholder;
structured context carries the schema keyword/path, a bounded `required_property` for required-field errors (plus truncation metadata when needed), instance type, bounded
scalar preview or collection size, and SHA-256/original-byte metadata whenever
text is truncated. This keeps each Worker-facing JSONL issue below the 1 MiB
protocol frame ceiling without dropping the issue, changing its ordinal, or
breaking the final logical issue-stream hash.

`tidas ruleset --format json` validates and returns the packaged methodology
catalog. `tidas ruleset --id <RULESET_ID> --format json` returns its ordered
rules; unknown ids use the usage exit class. Public statements, locations and
source references come from the exact W8 index; severity, phases, blocker
defaults, profile membership and local-only rules remain toolkit policy. The
catalog is composed directly from the verified public definitions and
toolkit-owned profile policy; no old mixed-file input is required. The
serialized catalog retains its historical fields and fingerprint for W11
consumer compatibility.

## Exit classes

| Class | Code | Meaning |
| --- | ---: | --- |
| `success` | 0 | operation completed successfully |
| `data-issues` | 2 | operation completed and found domain data issues |
| `usage` | 64 | command syntax or option value is invalid |
| `unavailable` | 69 | known Rust function is not yet available |
| `internal` | 70 | invariant, setup, or internal serialization failed |
| `io` | 74 | report or required I/O failed |
| `cancelled` | 130 | shared cancellation token stopped the operation |

Clap usage/help text is written to stderr for malformed invocation. Successful
help, version flags, and completion generation exit zero.

Process validation reports `variable_parameter_reference_missing` at the exchange reference if the corresponding `@name` is absent from the mathematical relations in `processInformation`. Names must match exactly. Schema violations remain independent findings.

## Validation contract

Public CLI changes must prove:

- exactly seven top-level product commands and no legacy aliases
- help for the root and every product command
- deterministic completions for Bash, Elvish, Fish, PowerShell, and Zsh
- configuration precedence and invocation-context fields
- clean stdout for JSON, report-file, and completion modes
- deterministic repeated JSON
- all affected exit classes
- migration parity fixtures whose semantics are sourced from the frozen Python
  oracle without preserving legacy command names or flag layouts
- Rust 1.98.1 fmt, clippy, tests, and the four-platform CI matrix

`required_property` is additive diagnostic context. Missing Process/LifecycleModel validation or complianceDeclarations still produces ordinary schema errors; downstream import-result filtering does not change this validator, its schemas, severities, counts or pass/fail rules.

## Allocation/reference coverage

TIDAS package, document-batch and selected reference-closure reports include
optional `semantic_coverage` for `tidas.process-allocation-reference.v1` when
Processes were analyzed. Counts distinguish passed, invalid, unresolved and
not applicable checks. Unresolved applicable Flow evidence emits an error,
prevents strict success, and marks the CLI operation's completeness partial.
Known invalid evidence is a complete negative result. Schema-only validation
also runs this consumer policy; absence of applicable evidence cannot satisfy it.

The field is absent when no Process was analyzed and in historical reports;
absence proves no profile coverage. Updated native schemas accept historical
reports. Older strict readers may reject the new field, so native release and
consumer adoption must qualify the new contract/profile and exact package/asset
fingerprint together. This source change does not publish a Toolkit release or
change the Worker's `TIDAS_EXPECTED_VERSION`; those require explicit release and
consumer qualification. Authored reference IDs and allocation data are preserved.

Selected closure reports also expose `semantic_diagnostics` with precise Process
file/field paths and profile context, an exact total issue count, and up to 256
findings with explicit truncation. Direct release validation and every build
validation/profile coverage preserve unresolved partial completeness. Semantic
analysis uses conservative additional memory reservation for its finding and
coverage projections; exhausted budgets fail before successful publication.

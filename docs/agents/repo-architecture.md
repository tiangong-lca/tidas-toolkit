---
title: tidas-tools Architecture Notes
docType: guide
scope: repo
status: active
authoritative: false
owner: tidas-tools
language: en
whenToUse:
  - when building a mental model before changing domain logic, assets, validation, distribution, or dispatch automation
  - when deciding which crate or repository owns a behavior
whenToUpdate:
  - when crate ownership, asset locations, release architecture, or downstream dispatch changes
checkPaths:
  - assets/spec/**
  - docs/agents/repo-architecture.md
  - AGENTS.md
  - .docpact/config.yaml
  - Cargo.toml
  - Cargo.lock
  - rust-toolchain.toml
  - crates/**
  - contracts/**
  - assets/**
  - packaging/**
  - migration/**
  - .github/dependabot.yml
  - .github/workflows/**
  - .github/actions/native-xml/**
  - .githooks/pre-push
  - scripts/**
lastReviewedAt: 2027-01-02
lastReviewedCommit: 7b53f5e2947e608fe15f09c10ca9cf27b2873ed5
lastReviewedNote: "Issue #377: Documented tidas-validation flow_reference_name, inventory_triage, and document-analysis.v1 protocol modules."
related:
  - ../../AGENTS.md
  - ../../.docpact/config.yaml
  - ./cli-contract.md
  - ./repo-validation.md
  - ../../README.md
---

# Repository architecture

## Product shape

The repository builds one executable, `tidas`, with seven top-level commands:
`convert`, `import`, `export`, `validate`, `release`, `ruleset`, and `version`.
The CLI parses and routes; reusable crates own all domain behavior. No
alternate executable or runtime fallback is part of the product.

| Path | Stable responsibility |
| --- | --- |
| `crates/tidas-cli` | unified executable, invocation context, output routing, completion, cancellation wiring, thin dispatch |
| `crates/tidas-contracts` | stable operation reports, diagnostics, artifacts, completeness, exit classes |
| `crates/tidas-runtime` | bounded queues, memory reservations, cancellation, deterministic spools |
| `crates/tidas-conversion` | bidirectional TIDAS JSON/eILCD XML transformation with schema-ordered ILCD output and atomic publication |
| `crates/tidas-import` | format detection, disk-backed canonicalization, TIDAS/ILCD publication, bundles, mapping |
| `crates/tidas-export` | repeatable-read PostgreSQL extraction, S3-compatible streaming, deterministic ZIP |
| `crates/tidas-validation` | offline TIDAS JSON and ILCD/XSD validation, semantic indexes, batch protocol, flow reference name checks, inventory triage, and `document-analysis.v1` |
| `crates/tidas-release` | exact closure, schema-ordered ILCD derivation, native gates, deterministic release packages |
| `crates/tidas-rulesets` | public-definition/profile-policy composition, methodology catalog validation, profile selection, fingerprinting |
| `crates/tidas-references` | side-effect-free reference extraction |
| `crates/tidas-xml` | streaming XML inspection and serialized native XSD/XSLT boundary |
| `crates/tidas-dist` | internal deterministic archive/checksum/smoke/SBOM/package-manager tooling |
| root `tidas-assets` package | embedded assets, paired-schema validation, byte lock, fingerprint |
| `contracts/**` | authoritative stable machine schemas |
| `assets/**` | executable schemas, methodologies, validation indexes, XSD, XSLT, XML references |

## Stable contracts and runtime

Machine contracts use explicit `tidas.*.v1` identifiers, deny unknown fields
at stable typed boundaries, and emit deterministic LF-terminated UTF-8 JSON.
Breaking meaning requires a new schema version. Output does not depend on wall
clock, locale, checkout root, or unordered iteration.

Large-data domains receive one cancellation token, explicit memory budget, and
bounded queue capacity. Unbounded details stream to deterministic disk spools;
operation reports retain bounded summaries and hashes. Publication stages in a
sibling temporary path and commits atomically.

## Domain flow

Conversion traverses sorted package trees, rejects symlinks and invalid XML
text, uses deterministic envelope sidecars for top-level TIDAS metadata, locks
target assets, and reports a cross-platform output-tree hash. TIDAS-to-ILCD
conversion orders every known dataset object from the integrity-locked target
eILCD XSD catalog before XML serialization, so source JSON member order cannot
violate an ILCD `xs:sequence`. A semantic projection layer handles
representation differences without changing the TIDAS schemas: target-safe
XML is paired with `.tidas-recovery.json` fragments, and reverse conversion
must reproduce the source semantic hash. Release conversion reuses the same
projection, ordering, XSD-validation, and recovery components.

The Process projection stores a legacy `@numberOfExchanges` attribute
on the root `exchanges` element as a single recovery entry. Restoring
the entire container would hide edits to individual exchange amounts
before the semantic hash check. Other paths keep their existing handling.

The official eILCD SDK 2.1.1 allows at most one LifecycleModel
`lifeCycleModelInformation/dataSetInformation/common:generalComment`, even
though its text type carries a language attribute. After the existing
same-language fragment merge, conversion projects multiple languages at this
exact field into one `xml:lang="mul"` text with `[language]` labels and blank-line
separators in source language order. Every text remains readable; the recovery
sidecar restores the original field, including duplicate fragments and their
order. Single-language comments and Process multilingual fields retain their
existing behavior. Canonical TIDAS bytes and the locked XSD are not rewritten.
This projection requires the recovery sidecar for exact structured multilingual
round-trip; a consumer reading XML alone sees a labeled mixed-language note.

Process `quantitativeReference/functionalUnitOrOther` preserves ordered localized
fragments, including repeated languages. Its eILCD XSD permits repeated elements
without language uniqueness and limits each text to 500 characters; generic
language merging would turn valid fragments into an oversized element. This
path does not gain recovery entries for unchanged fragments, so the existing
semantic hash check still detects edits to projected XML. Other unique-language
fields and singleton LifecycleModel comments retain their own projection rules.
This conversion compatibility does not redefine a consumer's authoring policy.

For Process datasets, the projected XML carries both
`common:referenceYear` and optional `common:dataSetValidUntil` as text, a
present empty `LCIMethodAndAllocation` as an empty element, and a single
`<exchange>` as a single XML child element. Forward projection
does not add type-only recovery entries for these fields: an entry for an
unchanged year, empty method, or singleton exchange could overwrite an XML edit
before the semantic hash check. After any recovery-sidecar hash check, reverse
conversion restores schema-defined integer years, the empty method object,
array wrapping for singleton `exchanges.exchange` and `common:class` elements,
and integer `referenceToReferenceProcess` for `LifeCycleModel` datasets, also
for packages without recovery sidecars. A matching normalized semantic hash
alone does not establish native TIDAS schema validity.

A Flow's `classificationInformation` requires list-valued `common:category`
in `common:elementaryFlowCategorization` and list-valued `common:class` in each
`common:classification`. The reverse conversion step wraps a lone object at
these paths after verification, including for XML without recovery metadata.
Other dataset kinds have their own shape requirements. Generic XML parsing
and the normalized semantic comparison stay independent of this repair.

Import detects EcoSpold 1/2, SimaPro CSV, openLCA JSON-LD, openLCA process
XLSX, and ILCD. Adapters stream into disk-backed canonical entities/exchanges;
typed normalization and preflight run before TIDAS and optional ILCD writers.
Requested outputs are validated before one atomic commit.
For ILCD Process imports, a non-flow quantitative reference is carried through
the disk-backed entity and writer as a textual accounting basis. The writer
does not choose the first elementary output as a reference Flow, and it does
not invent a process type absent from that ILCD source. The public Process
schema that admits this form is owned by tidas-spec and imported from its exact
reviewed 0.2.3 candidate. eILCD projection keeps the Process information
reference in XML while omitting only the TIDAS-specific exchange flag.
The same importer carries bilingual Process/Source names, general and use
advice, technology applicability, source citation and description, and
exchange derivation comments in their native fields. It resolves an ILCD
Process source reference to the imported Source UUID/version and canonical
package URI while recording the original ILCD reference in source trace; a
missing or version-mismatched referenced Source fails before publication.
ILCD exchange internal IDs remain stable through TIDAS and eILCD so human
review can bind a calculation to its original row.
An untyped non-flow quantitative basis fails with an explicit import issue
instead of promoting the first pollutant output to a reference Flow. A
package-local Source URI must resolve to the imported Source record's file;
external URIs remain in source trace while the canonical package link targets
their declared Source UUID.

For EcoSpold 1/2 imports, `outputGroup="0"` explicitly binds the quantitative
reference exchange (`isQuantitativeReference: true`), and EcoSpold 1 checks
`referenceFunction` amount/unit consistency. Missing or unparseable exchange
amounts are never silently zeroed: the adapter emits `missing_exchange_amount`
and marks `amountMissing: true`, while the Process writer and mapping export
record `Unknown derivation` and explicit placeholder review metadata. EcoSpold
1 also preserves `dataset/@number` and `dataSetInformation/@type` provenance,
links unique flow- and unit/dimension-compatible cross-dataset providers
without inventing bogus providers, parses `<flowData><allocation>` into
normalized TIDAS allocations, handles BAFU singular/waste/immaterial
compartments (matching non-urban/low-population/high-stack air subcompartments
before urban air), long locations, and SI unit conversions, and maps verified
EcoSpold 1 elementary flows via the Rust-embedded versioned
`bafu-ecospold1-ef31.v2` crosswalk in
`crates/tidas-import/src/normalization/ecospold_ef31_crosswalk.rs` and
`ecospold_ef31_crosswalk_extended.rs` (keeping
`assets/asset-lock.v1.json` untouched) while warning via
`crosswalk_identifier_conflict` on conflicting recognized name/CAS identifiers
and `unmapped_elementary_flow` for unmapped elementary flows.

Export reads one repeatable-read, read-only PostgreSQL snapshot, streams
records through bounded workers, optionally retrieves S3-compatible object
bodies by chunk, and creates one deterministic archive without serializing
credentials.

Validation resolves only embedded assets. Draft 7 schema resources and ILCD
XSD contexts are compiled offline and reused. Native TIDAS schema/semantic
validation remains independent of conversion; complete TIDAS compatibility
validation (`tidas-release::validate_tidas_eilcd_compatibility`, invoked by the
thin `tidas-cli` `cmd/*` dispatcher) composes native validation with actual
eILCD projection, XSD validation, and semantic recovery in a sibling temporary
workspace on the input's filesystem when writable. This keeps dependency
direction acyclic while making a successful user-facing validation a
convertibility guarantee. Issue details stream or are
discarded; batch evidence preflights content hashes and publishes a final
logical stream hash only after drift-free completion. Schema diagnostics
describe rejected instances through bounded summaries and content hashes
rather than embedding arbitrarily large instance values in JSONL events.
Both issue and batch-event spools use one atomic destination helper. On
Windows, it creates and persists the temporary file through the same
extended-length parent path when a task workspace is deeply nested, while
the report retains the path supplied by the caller. Other platforms retain
their existing path behavior.

Release consumes finalized UUID/version decisions. It resolves exact
standalone/full closure, derives schema-ordered ILCD, runs native validation and
semantic round-trip gates, and publishes two TIDAS plus two ILCD archives by
default. An explicit Result Process-only profile publishes one TIDAS/ILCD pair
from exact Result roots and genuine dependencies without fabricating Unit or
Model data. Its v2 report preserves the four-package v1 consumer contract.
Package validation can persist a caller-requested NDJSON issue spool; a failed
build retains it and exposes it as an operation-report artifact, while a
successful build removes it so only failure evidence remains.

### Annual evidence during native import

The Process writer, mapping and issue spool use the same decision in
`tidas-import/src/writers/process.rs`. The reader retains the original trace.
The writer accepts only a complete numeric prefix, unit or product context and
an explicit annual denominator. It preserves the source text and never supplies
a default quantity, unit or period. Missing evidence has a required empty array
and a per-Process note. The canonical store streams the review pass with
cancellation checks. Consumers remain responsible for interpreting a supported
quantity, checking units and deciding whether the source describes supply,
market consumption or production.

## Asset ownership

`assets/tidas/schemas/**` and `assets/tidas/schemas_zh/**` must have identical
file sets and identical structure after removing localized `description`
members. All documents must be valid Draft 7 schemas and every local `$ref`
must resolve inside its language catalog.

`assets/tidas/schema.lock.json` records per-language content and contract hashes.
`assets/asset-lock.v1.json` records every executable asset path, kind, length,
and SHA-256. `cargo run -p tidas-assets --bin tidas-asset-lock -- write`
regenerates the paired lock first and the full lock second; `check` validates
both. Root package `tidas-assets` gates maintainer-only tooling (`tidas-asset-lock`,
`schema_lock`, `spec_import`, `spec_pin`, and their six optional dependencies)
behind its default `maintainer` feature, while workspace runtime crates depend
on `tidas-assets` with `default-features = false` and reuse `OnceLock`-cached
embedded verification and direct single-asset lookups.

The public subset of that tree — 36 schemas, the two shared methodology
documents, and the paired `schema.lock.json` — is a generated copy of the
qualified 0.2.3 specification candidate from `tiangong-lca/tidas-spec`. It
contains 33 assets imported from the historical toolkit source and six public
assets authored or derived in the specification repository. Its
identity is Rust source in `crates/tidas-assets/src/spec_pin.rs`: package
version, archive SHA-256, manifest SHA-256, specification revision, and the
tools commit from which the imported subset was extracted. `tidas-asset-lock
spec-pin-env` renders that same identity as deterministic GitHub
environment-file entries for CI; automation must consume it rather than copy
the values into workflow YAML. `tidas-asset-lock
spec-import --archive <CANDIDATE>` validates
the archive, every declared file, the candidate's import manifest, and its
reviewed baseline before staging, and publishes with rollback on failure;
`tidas-asset-lock spec-check` proves the checked-in copy still matches and writes
nothing. Publication is rollback-safe rather than one indivisible multi-file
transaction: every destination is replaced by renaming a fully written file over
it, so no reader sees a truncated file, and any failure restores the prior bytes
and mode of everything already replaced. A reader that reads two files across
the rename window can still see one updated and one not-yet-updated file.
Writers are serialized by an exclusively created lock held across prior-state
capture, replacement, and rollback, so a failing import cannot undo a successful
one. Each import stages into its own exclusively created directory and removes
only that directory, so another writer's staging state is never touched.
Directory ownership is tracked explicitly: only directories the operation
actually created are removed, deepest first and only while empty, so a
pre-existing empty directory and every ancestor above the created chain survive
a rollback.
The pin is candidate qualification evidence, not a formal release claim.

Import provenance lives under `assets/spec/` — the candidate manifest verbatim
and a small pin record. That directory is deliberately outside the executable
asset roots (`assets/eilcd`, `assets/tidas`, `assets/validation_indexes`), so
adopting a specification does not by itself alter the asset set, the full lock,
or the runtime fingerprint derived from them. Adopting a candidate whose public
bytes genuinely differ *is* an executable-asset change and must be regenerated
and reviewed as one. The tools-owned runtime rulesets, the elementary taxonomy
extension, eILCD inputs, and validation indexes never come from the public
specification.

Only tools-owned elementary taxonomy changes may dispatch `tidas-sdk`
refresh automation. Generated SDK code remains downstream and never becomes
source of truth here.
The canonical sender is `tiangong-lca/tidas-toolkit` (repository ID
`936459656`, organization ID `327771381`); its dispatch targets
`tiangong-lca/tidas-sdks`. The `tidas_tools_changed` event and exact commit
payload retain their existing contract. The path filter is limited to
`elementary_flow_taxonomy_extension.v1.json`; public schemas and the shared
`tidas_flows.yaml`/`tidas_processes.yaml` methodology files are dispatched by
`tidas-spec` as `tidas_spec_released`. Token authorization must cover the
renamed downstream repository. Source/metadata-only changes do not dispatch
a generated SDK refresh.

W9 splits the catalog into two source layers. The exact candidate-bound
`assets/tidas/rules/public-rules.v1.json` supplies normative public definitions;
`runtime_profiles.v1.json` supplies toolkit-only execution policy and five
local rules. `tidas-rulesets` composes the runtime catalog from both at load
time without an old mixed-file input. `tidas-asset-lock public-rules-check`
independently verifies source identity, byte hashes, schemas, and composition.

## Offline schema registry

TIDAS schema validation prepares an explicit registry from the bundled schemas,
then compiles each category with its canonical base URI and a borrowed registry.
Registry preparation uses the non-fetching retriever; validator compilation is
explicitly offline. Registered relative references resolve locally and missing
HTTP/file references fail compilation. Regex evaluation failures remain schema
findings with bounded diagnostics; they are never treated as valid input.

## XML/XSD portability

- `quick-xml` owns strict streaming inspection.
- `libxml2` through `libxml` owns XSD validation (no native XSLT runtime is
  linked; bundled eILCD `.xsl` files remain static package assets).
- Native schema calls are serialized behind one process-wide lock.
- Development builds use platform libraries; release builds use pinned static
  inputs and reject build-machine runtime dependency leakage.
- Windows CI and release builds select the `x64-windows-static` XML triplet and
  Rust `crt-static` together. An explicit Cargo target keeps host proc-macro
  builds separate, and native binaries live under the target-specific output
  directory. The release job inspects normal/delayed DLL imports and rejects
  external VC runtime or XML DLL dependencies before packaging.
- Network and arbitrary filesystem resolution fail closed.

The supported product matrix is Linux x86_64/ARM64, macOS Apple Silicon,
and Windows x86_64. macOS Intel and Windows ARM64 are not supported.

## Distribution and release

Pull requests run Rust CI across the four supported targets, verify reproducible
packages, and qualify the complete crates.io set without credentials. Public
crates share one exact version; `tidas-dist` stays internal.

The internal `tidas-dist` notice collectors retain checksum-verified Cargo
normal/build source inputs, installed vcpkg target-port notices and original
Rust library notice material. The complete producer binds those inputs and
referenced terms to the actual executable, source commit, lock and toolchain.
Current notice collectors and package-manager metadata use canonical
`tidas-toolkit` source URLs. The v1 notice reader retains the old `tidas-tools`
metadata namespace only for releases through `0.3.0`; this compatibility does
not establish signature authority or change the executable, lock, notice or
archive integrity checks. Archived manifests and release requests stay intact.

Distribution-manifest v2 includes the digest and length of the complete native
notice manifest; package/verify require matching original material and the exact
archive inventory. Dependency edge scopes, target kinds and Rust source
supersets remain distinct from actual linkage. Original licensing explanations
and canonical reference terms retain separate attribution roles. See
`packaging/README.md` and `packaging/third-party-notices/README.md`.

A reviewed append-only `.github/releases/v<version>.json` binds a native
release to a full source commit. Its merge job creates/verifies the exact tag
and dispatches `rust-release.yml` at that tag. The tag run builds each native
archive twice, compares bytes, verifies checksums, executes packaged probes,
publishes the qualified crates, generates SBOM/attestation evidence, and then
creates the immutable GitHub Release.

Homebrew and Winget metadata derive from the same checksum set. External
package-manager submissions are separate approvals and do not rebuild.

The pre-cutover implementation is retained only in Git history and the tag
declared by `migration/final-python-line.json`; checked-in migration fixtures
remain immutable semantic evidence. They are not an active code, CI,
installation, release, or invocation surface.

## Repository boundaries

- `tiangong-lca/tidas-spec` owns the public specification, its human-facing
  schema source, and its language variants.
- `tiangong-lca/tidas-sdks` owns generated SDK packages.
- `tidas-tools` owns executable behavior, packaged runtime assets, and the
  pinned import of the public specification subset.
- `lca-workspace` owns multi-repo coordination and exact submodule integration.

A merged tidas-tools PR is not workspace integration. The root pointer must be
updated separately when the tracked delivery requires it.

## Local gate

A complete, valid branch-deletion-only input skips source validation because no
source is delivered. A clean known existing-branch range modifying only the
monitoring config and its focused `docs/dependency-maintenance.md` guide in both
the wire and cumulative canonical-Main ranges runs
strict Docpact on the exact wire commits; candidate drift or any unknown/new,
runtime/native/workflow/gate input, hidden index flag or unproved canonical
tracking context retains the complete versioned gate.
All such full paths keep the Rust-only audit, paired/full asset locks,
formatting, Clippy and workspace tests. See
`docs/agents/repo-validation.md` for focused and scale proof.


Native dependency setup is shared by package qualification and default-branch cache
seeding through `.github/actions/native-xml`. Reuse is limited to vcpkg binary
archives; installed native inputs and final product/notice outputs remain fresh.
Cache seeding owns no release, registry or attestation action. Package archive
location comes from existing Cargo metadata, preserving portable isolated builds.
The pinned Windows release and seed paths generate an external overlay containing
the complete builtin `x64-windows-static` triplet followed by a Release-only build
selection. Target/CRT/library linkage and dependency features stay unchanged.
Ordinary Windows Rust CI creates a separate overlay from the runner's builtin
triplet using the same generator. Its Cargo checks consume the Release XML
libraries from that runner installation. The pinned action's cache inputs still
include the generator.

## Process variables

For Process exchanges, `referenceToVariable` resolves against the exact `@name` under `processDataSet/processInformation/mathematicalRelations/variableParameter`. The semantic reader accepts singleton and list representations for lookup. The bundled schema independently determines which representations a document may use. A misplaced declaration directly under the dataset cannot satisfy a reference.

## Process allocation consumer profile

`tidas-validation::analyze_process_semantics` implements the Toolkit consumer
profile `tidas.process-allocation-reference.v1`. It is pure: callers provide
exact UUID/version Flow evidence and it never changes the Process or resolves
files/network resources. It separates authored quantitative-reference validity
from calculation applicability and exposes deterministic per-check coverage,
findings, complete allocation vectors and per-reference coefficients.

Package validation indexes only its explicit `flows` directory; document batches
index only manifest-listed Flow documents. Exact duplicates and unavailable or
wrong-version evidence stay unresolved. Product and Waste Flow targets accept
Input and Output exchanges; Elementary Flow is excluded only from allocation
targets. Indexed content hashes are rechecked before successful publication.
Reference-closure admission analyzes only selected exact closure members and
rechecks their frozen index hashes. Evidence and analysis use the shared memory
budget and cancellation checks; no ambient resolver or latest-version fallback
is available.

Bounded callers reserve dense projections before invoking the pure analyzer using
`process_semantic_projection_memory_bytes`: checked exchange × reference and
exchange × legacy-share cardinalities include transient projection copying.
Linear input-size reservations are separate and cannot bound these products.
Overflow/budget failure prevents successful package/batch/closure publication.
Numeric IDs use finite integer JSON-number semantics in 0–999999, including
parsed `1.0`, `1e0` and negative zero, matching the SDK consumer profile.

## Flow reference names, inventory triage, and document analysis

`crates/tidas-validation` also exposes three pure, offline modules matching the
shared TypeScript SDK wire contracts without introducing any new external
dependencies beyond already-locked workspace crates (`num-bigint`, `regex`,
`unicode-normalization`):

- `flow_reference_name` (`tidas.process-flow-reference-name.v1`): canonical
  Flow description composition, exact Process exchange Flow reference name
  checking, exact decimal `meanAmount`/`resultingAmount` conflict detection,
  and localized language deduplication.
- `inventory_triage` (`inventory_triage.v1`): 12-rule deterministic structural
  triage for normalized evidence (`analyze_inventory_triage`) and raw TIDAS
  documents (`analyze_tidas_inventory_triage`) plus two-pass atomic
  preimage-protected operation application (`apply_inventory_triage_operations`).
- `analysis` (`document-analysis.v1`): single-spawn dispatcher consumed by
  `tidas validate --protocol document-analysis.v1` for batched schema
  validation, Process semantics, Flow reference names, inventory triage,
  bundled schema/methodology contract packs, and combined validation bundles.

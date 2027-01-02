use std::collections::BTreeMap;
use std::sync::OnceLock;

use jsonschema::error::ValidationErrorKind;
use jsonschema::{Registry, Validator};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use thiserror::Error;
use tidas_assets::{AssetKind, bundled_assets};
use tidas_runtime::sha256_hex;

use crate::contracts::ValidationIssueV1;

const SCHEMA_ASSET_PREFIX: &str = "assets/tidas/schemas/";
const SCHEMA_BASE_URI: &str = "https://tiangong.earth/assets/tidas/schemas/";
const MAX_SCHEMA_MESSAGE_BYTES: usize = 16 * 1024;
const MAX_INSTANCE_PREVIEW_BYTES: usize = 256;
const MAX_LOCATION_BYTES: usize = 4 * 1024;

#[derive(Clone, Copy, Debug, Deserialize, Eq, Ord, PartialEq, PartialOrd, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum TidasCategory {
    Contacts,
    Flowproperties,
    Flows,
    Lciamethods,
    Lifecyclemodels,
    Processes,
    Sources,
    Unitgroups,
}

pub const SUPPORTED_TIDAS_CATEGORIES: [TidasCategory; 8] = [
    TidasCategory::Contacts,
    TidasCategory::Flowproperties,
    TidasCategory::Flows,
    TidasCategory::Lciamethods,
    TidasCategory::Lifecyclemodels,
    TidasCategory::Processes,
    TidasCategory::Sources,
    TidasCategory::Unitgroups,
];

impl TidasCategory {
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Contacts => "contacts",
            Self::Flowproperties => "flowproperties",
            Self::Flows => "flows",
            Self::Lciamethods => "lciamethods",
            Self::Lifecyclemodels => "lifecyclemodels",
            Self::Processes => "processes",
            Self::Sources => "sources",
            Self::Unitgroups => "unitgroups",
        }
    }

    const fn index(self) -> usize {
        match self {
            Self::Contacts => 0,
            Self::Flowproperties => 1,
            Self::Flows => 2,
            Self::Lciamethods => 3,
            Self::Lifecyclemodels => 4,
            Self::Processes => 5,
            Self::Sources => 6,
            Self::Unitgroups => 7,
        }
    }

    fn schema_filename(self) -> String {
        format!("tidas_{}.json", self.as_str())
    }

    pub(crate) fn parse(value: &str) -> Option<Self> {
        SUPPORTED_TIDAS_CATEGORIES
            .into_iter()
            .find(|category| category.as_str() == value)
    }
}

static BUNDLED_SCHEMA_CATALOG: OnceLock<SchemaCatalog> = OnceLock::new();

pub(crate) struct SchemaCatalog {
    schemas: BTreeMap<String, Value>,
    registry: OnceLock<Registry<'static>>,
    compiled: [OnceLock<TidasValidator>; 8],
}

impl SchemaCatalog {
    fn from_schemas(schemas: BTreeMap<String, Value>) -> Self {
        Self {
            schemas,
            registry: OnceLock::new(),
            compiled: std::array::from_fn(|_| OnceLock::new()),
        }
    }

    pub(crate) fn bundled() -> Result<&'static Self, SchemaError> {
        if let Some(catalog) = BUNDLED_SCHEMA_CATALOG.get() {
            return Ok(catalog);
        }
        let loaded = Self::load()?;
        Ok(BUNDLED_SCHEMA_CATALOG.get_or_init(|| loaded))
    }

    pub(crate) fn load() -> Result<Self, SchemaError> {
        let mut schemas = BTreeMap::new();
        for asset in bundled_assets()
            .into_iter()
            .filter(|asset| asset.kind == AssetKind::JsonSchema)
        {
            let Some(filename) = asset.path.strip_prefix(SCHEMA_ASSET_PREFIX) else {
                continue;
            };
            let asset_path = asset.path.clone();
            let mut schema: Value = serde_json::from_slice(asset.bytes).map_err(|source| {
                SchemaError::InvalidAsset {
                    path: asset_path,
                    source,
                }
            })?;
            let object = schema
                .as_object_mut()
                .ok_or_else(|| SchemaError::AssetNotObject(filename.to_owned()))?;
            object.insert(
                "$id".to_owned(),
                Value::String(format!("{SCHEMA_BASE_URI}{filename}")),
            );
            schemas.insert(filename.to_owned(), schema);
        }
        if schemas.is_empty() {
            return Err(SchemaError::NoSchemas);
        }
        Ok(Self::from_schemas(schemas))
    }

    fn registry(&self, filename: &str) -> Result<&Registry<'static>, SchemaError> {
        if let Some(registry) = self.registry.get() {
            return Ok(registry);
        }
        let resources = self.schemas.iter().map(|(resource_name, schema)| {
            (format!("{SCHEMA_BASE_URI}{resource_name}"), schema.clone())
        });
        let registry = Registry::new()
            .extend(resources)
            .and_then(jsonschema::RegistryBuilder::prepare)
            .map_err(|source| SchemaError::Compile {
                filename: filename.to_owned(),
                reason: source.to_string(),
            })?;
        Ok(self.registry.get_or_init(|| registry))
    }

    pub(crate) fn cached_validator(
        &self,
        category: TidasCategory,
    ) -> Result<&TidasValidator, SchemaError> {
        let slot = &self.compiled[category.index()];
        if let Some(validator) = slot.get() {
            return Ok(validator);
        }
        let validator = self.validator(category)?;
        Ok(slot.get_or_init(|| validator))
    }

    pub(crate) fn validator(&self, category: TidasCategory) -> Result<TidasValidator, SchemaError> {
        let filename = category.schema_filename();
        let root = self
            .schemas
            .get(&filename)
            .ok_or_else(|| SchemaError::MissingCategory(filename.clone()))?;
        let registry = self.registry(&filename)?;
        let validator = jsonschema::draft7::options()
            .with_base_uri(format!("{SCHEMA_BASE_URI}{filename}"))
            .with_registry(registry)
            .offline()
            .with_format("cas-number", is_valid_cas_number)
            .should_validate_formats(true)
            .build(root)
            .map_err(|source| SchemaError::Compile {
                filename,
                reason: source.to_string(),
            })?;
        Ok(TidasValidator {
            category,
            validator,
        })
    }
}

pub(crate) struct TidasValidator {
    category: TidasCategory,
    validator: Validator,
}

impl TidasValidator {
    pub(crate) fn issues<'a>(
        &'a self,
        instance: &'a Value,
        file_path: &'a str,
    ) -> impl Iterator<Item = ValidationIssueV1> + 'a {
        self.validator.iter_errors(instance).map(move |error| {
            let raw_location = error.instance_path().to_string();
            let location = raw_location
                .strip_prefix('/')
                .unwrap_or(&raw_location)
                .to_owned();
            let location = if location.is_empty() {
                "<root>".to_owned()
            } else {
                location
            };
            let bounded_location = bounded_text(&location, MAX_LOCATION_BYTES);
            let schema_path = error.schema_path().to_string();
            let detail = error.masked_with("<instance>").to_string();
            let raw_message = format!(
                "Schema error at {} (keyword: {}): {detail}",
                bounded_location.value,
                schema_keyword(error.kind())
            );
            let bounded_message = bounded_text(&raw_message, MAX_SCHEMA_MESSAGE_BYTES);
            let message = bounded_message.value.clone();
            let mut issue = ValidationIssueV1::error(
                "schema_error",
                self.category.as_str(),
                file_path,
                &bounded_location.value,
                message,
            );
            issue.context.insert(
                "schema_keyword".to_owned(),
                Value::String(schema_keyword(error.kind()).to_owned()),
            );
            issue
                .context
                .insert("schema_path".to_owned(), Value::String(schema_path));
            if let ValidationErrorKind::Required { property } = error.kind()
                && let Some(property) = property.as_str()
            {
                let bounded = bounded_text(property, MAX_LOCATION_BYTES);
                issue.context.insert(
                    "required_property".to_owned(),
                    Value::String(bounded.value.clone()),
                );
                add_truncation_context("required_property", &bounded, &mut issue.context);
            }
            if let ValidationErrorKind::Type { kind } = error.kind() {
                let expected = match kind {
                    jsonschema::error::TypeKind::Single(ty) => ty.to_string(),
                    jsonschema::error::TypeKind::Multiple(tys) => {
                        let mut parts: Vec<String> =
                            tys.into_iter().map(|t| t.to_string()).collect();
                        parts.sort();
                        parts.join(" | ")
                    }
                };
                issue
                    .context
                    .insert("expected_type".to_owned(), Value::String(expected));
            }
            add_instance_context(error.instance(), &mut issue.context);
            add_truncation_context("location", &bounded_location, &mut issue.context);
            add_truncation_context("diagnostic", &bounded_message, &mut issue.context);
            issue
        })
    }
}

struct BoundedText {
    value: String,
    original_bytes: Option<usize>,
    sha256: Option<String>,
}

fn bounded_text(value: &str, max_bytes: usize) -> BoundedText {
    if value.len() <= max_bytes {
        return BoundedText {
            value: value.to_owned(),
            original_bytes: None,
            sha256: None,
        };
    }
    let prefix = utf8_prefix(value, max_bytes);
    BoundedText {
        value: prefix.to_owned(),
        original_bytes: Some(value.len()),
        sha256: Some(sha256_hex(value.as_bytes())),
    }
}

fn utf8_prefix(value: &str, max_bytes: usize) -> &str {
    let mut end = value.len().min(max_bytes);
    while !value.is_char_boundary(end) {
        end -= 1;
    }
    &value[..end]
}

fn add_truncation_context(
    prefix: &str,
    bounded: &BoundedText,
    context: &mut BTreeMap<String, Value>,
) {
    let (Some(original_bytes), Some(sha256)) = (bounded.original_bytes, bounded.sha256.as_ref())
    else {
        return;
    };
    context.insert(format!("{prefix}_truncated"), Value::Bool(true));
    context.insert(
        format!("{prefix}_original_bytes"),
        Value::from(original_bytes as u64),
    );
    context.insert(format!("{prefix}_sha256"), Value::String(sha256.clone()));
}

fn add_instance_context(instance: &Value, context: &mut BTreeMap<String, Value>) {
    context.insert(
        "instance_type".to_owned(),
        Value::String(instance_type(instance).to_owned()),
    );
    match instance {
        Value::Null => {}
        Value::Bool(value) => {
            context.insert("instance_preview".to_owned(), Value::Bool(*value));
        }
        Value::Number(value) => {
            context.insert("instance_preview".to_owned(), Value::Number(value.clone()));
        }
        Value::String(value) => {
            context.insert(
                "instance_byte_length".to_owned(),
                Value::from(value.len() as u64),
            );
            let preview = bounded_text(value, MAX_INSTANCE_PREVIEW_BYTES);
            context.insert(
                "instance_preview".to_owned(),
                Value::String(preview.value.clone()),
            );
            add_truncation_context("instance_preview", &preview, context);
        }
        Value::Array(values) => {
            context.insert(
                "instance_item_count".to_owned(),
                Value::from(values.len() as u64),
            );
        }
        Value::Object(values) => {
            context.insert(
                "instance_property_count".to_owned(),
                Value::from(values.len() as u64),
            );
        }
    }
}

const fn instance_type(instance: &Value) -> &'static str {
    match instance {
        Value::Null => "null",
        Value::Bool(_) => "boolean",
        Value::Number(_) => "number",
        Value::String(_) => "string",
        Value::Array(_) => "array",
        Value::Object(_) => "object",
    }
}

const fn schema_keyword(kind: &ValidationErrorKind) -> &'static str {
    match kind {
        ValidationErrorKind::AdditionalItems { .. } => "additionalItems",
        ValidationErrorKind::AdditionalProperties { .. } => "additionalProperties",
        ValidationErrorKind::AnyOf { .. } => "anyOf",
        ValidationErrorKind::BacktrackLimitExceeded { .. }
        | ValidationErrorKind::Pattern { .. } => "pattern",
        ValidationErrorKind::Constant { .. } => "const",
        ValidationErrorKind::Contains => "contains",
        ValidationErrorKind::ContentEncoding { .. } | ValidationErrorKind::FromUtf8 { .. } => {
            "contentEncoding"
        }
        ValidationErrorKind::ContentMediaType { .. } => "contentMediaType",
        ValidationErrorKind::Custom { .. } => "custom",
        ValidationErrorKind::Enum { .. } => "enum",
        ValidationErrorKind::ExclusiveMaximum { .. } => "exclusiveMaximum",
        ValidationErrorKind::ExclusiveMinimum { .. } => "exclusiveMinimum",
        ValidationErrorKind::FalseSchema => "falseSchema",
        ValidationErrorKind::Format { .. } => "format",
        ValidationErrorKind::MaxContains { .. } => "maxContains",
        ValidationErrorKind::MaxItems { .. } => "maxItems",
        ValidationErrorKind::Maximum { .. } => "maximum",
        ValidationErrorKind::MaxLength { .. } => "maxLength",
        ValidationErrorKind::MaxProperties { .. } => "maxProperties",
        ValidationErrorKind::MinContains { .. } => "minContains",
        ValidationErrorKind::MinItems { .. } => "minItems",
        ValidationErrorKind::Minimum { .. } => "minimum",
        ValidationErrorKind::MinLength { .. } => "minLength",
        ValidationErrorKind::MinProperties { .. } => "minProperties",
        ValidationErrorKind::MultipleOf { .. } => "multipleOf",
        ValidationErrorKind::Not { .. } => "not",
        ValidationErrorKind::OneOfMultipleValid { .. }
        | ValidationErrorKind::OneOfNotValid { .. } => "oneOf",
        ValidationErrorKind::PropertyNames { .. } => "propertyNames",
        ValidationErrorKind::Required { .. } => "required",
        ValidationErrorKind::Type { .. } => "type",
        ValidationErrorKind::UnevaluatedItems { .. } => "unevaluatedItems",
        ValidationErrorKind::UnevaluatedProperties { .. } => "unevaluatedProperties",
        ValidationErrorKind::UniqueItems => "uniqueItems",
        ValidationErrorKind::Referencing(_) => "$ref",
    }
}

#[must_use]
pub fn is_valid_cas_number(value: &str) -> bool {
    let mut parts = value.rsplitn(2, '-');
    let Some(check_part) = parts.next() else {
        return false;
    };
    if check_part.len() != 1 || !check_part.as_bytes()[0].is_ascii_digit() {
        return false;
    }
    let check_digit = check_part.as_bytes()[0] - b'0';
    let Some(body) = parts.next() else {
        return false;
    };
    let Some((first, second)) = body.split_once('-') else {
        return false;
    };
    if !(2..=7).contains(&first.len())
        || second.len() != 2
        || !first.bytes().all(|byte| byte.is_ascii_digit())
        || !second.bytes().all(|byte| byte.is_ascii_digit())
    {
        return false;
    }
    let checksum = first
        .bytes()
        .chain(second.bytes())
        .rev()
        .enumerate()
        .map(|(index, byte)| u64::from(byte - b'0') * (index as u64 + 1))
        .sum::<u64>();
    checksum % 10 == u64::from(check_digit)
}

#[derive(Debug, Error)]
pub enum SchemaError {
    #[error("no bundled TIDAS JSON schemas were found")]
    NoSchemas,
    #[error("bundled schema {0} is not a JSON object")]
    AssetNotObject(String),
    #[error("missing bundled category schema {0}")]
    MissingCategory(String),
    #[error("bundled schema {path} is invalid JSON: {source}")]
    InvalidAsset {
        path: String,
        source: serde_json::Error,
    },
    #[error("failed to compile bundled schema {filename}: {reason}")]
    Compile { filename: String, reason: String },
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn cas_number_contract_matches_the_python_oracle() {
        assert!(is_valid_cas_number("64-17-5"));
        assert!(is_valid_cas_number("7732-18-5"));
        assert!(!is_valid_cas_number("64-17-6"));
        assert!(!is_valid_cas_number("64-17-05"));
        assert!(!is_valid_cas_number("64-17-+5"));
        assert!(!is_valid_cas_number("2023600"));
        assert!(!is_valid_cas_number(" 64-17-5 "));
    }

    #[test]
    fn every_supported_category_compiles_offline() {
        let catalog = SchemaCatalog::load().unwrap();
        for category in SUPPORTED_TIDAS_CATEGORIES {
            catalog.validator(category).unwrap();
        }
    }

    #[test]
    fn registry_resolves_bundled_refs_and_rejects_unregistered_locations() {
        let root_name = "tidas_contacts.json";
        let root_uri = format!("{SCHEMA_BASE_URI}{root_name}");
        let catalog_for = |reference: &str, extra: Option<Value>| {
            let mut schemas = BTreeMap::from([(
                root_name.to_owned(),
                json!({"$id": root_uri, "$schema": "http://json-schema.org/draft-07/schema#", "$ref": reference}),
            )]);
            if let Some(schema) = extra {
                schemas.insert("shared.json".to_owned(), schema);
            }
            SchemaCatalog::from_schemas(schemas)
        };
        let validator = catalog_for("shared.json", Some(json!({"type": "string"})))
            .validator(TidasCategory::Contacts)
            .unwrap();
        assert_eq!(validator.issues(&json!("valid"), "fixture.json").count(), 0);
        let bad = json!(42);
        let issues = validator.issues(&bad, "fixture.json").collect::<Vec<_>>();
        assert_eq!(issues.len(), 1);
        assert_eq!(issues[0].context["schema_keyword"], "type");

        let file = tempfile::NamedTempFile::new().unwrap();
        std::fs::write(file.path(), br#"{"type":"string"}"#).unwrap();
        let file_uri = format!(
            "file:///{}",
            file.path()
                .display()
                .to_string()
                .replace('\\', "/")
                .trim_start_matches('/')
        );
        for reference in [
            "missing.json",
            "https://example.invalid/schema.json",
            &file_uri,
        ] {
            assert!(
                matches!(
                    catalog_for(reference, None).validator(TidasCategory::Contacts),
                    Err(SchemaError::Compile { .. })
                ),
                "unregistered resource must not be loaded: {reference}"
            );
        }
    }

    #[test]
    fn shared_enum_and_const_errors_keep_bounded_structured_diagnostics() {
        let schema = json!({
            "type": "object",
            "properties": {"choice": {"enum": ["a", "b"]}, "fixed": {"const": "expected"}},
        });
        let validator = TidasValidator {
            category: TidasCategory::Contacts,
            validator: jsonschema::draft7::options()
                .offline()
                .build(&schema)
                .unwrap(),
        };
        let instance = json!({"choice": "敏感".repeat(100_000), "fixed": "wrong"});
        let issues = validator
            .issues(&instance, "fixture.json")
            .collect::<Vec<_>>();
        assert_eq!(issues.len(), 2);
        for (keyword, path) in [
            ("enum", "/properties/choice/enum"),
            ("const", "/properties/fixed/const"),
        ] {
            let issue = issues
                .iter()
                .find(|issue| issue.context["schema_keyword"] == keyword)
                .unwrap();
            assert_eq!(issue.context["schema_path"], path);
            assert!(issue.message.len() <= MAX_SCHEMA_MESSAGE_BYTES);
            assert!(!issue.message.contains("敏感"));
        }
    }

    #[test]
    fn array_cardinality_and_pattern_issues_keep_distinct_keywords() {
        assert_eq!(
            schema_keyword(&ValidationErrorKind::MaxContains { limit: 1 }),
            "maxContains"
        );
        assert_eq!(
            schema_keyword(&ValidationErrorKind::MinContains { limit: 2 }),
            "minContains"
        );
        let schema = json!({"type": "string", "pattern": "^abc$"});
        let validator = jsonschema::draft7::options()
            .offline()
            .build(&schema)
            .unwrap();
        assert!(validator.is_valid(&json!("abc")));
        let other = json!("def");
        let error = validator.validate(&other).unwrap_err();
        assert_eq!(schema_keyword(error.kind()), "pattern");
    }

    #[test]
    fn regex_evaluation_failure_is_reported_as_a_pattern_issue() {
        let schema = json!({"type": "string", "pattern": "(?<=ab)c"});
        let validator = TidasValidator {
            category: TidasCategory::Contacts,
            validator: jsonschema::draft7::options()
                .with_pattern_options(jsonschema::PatternOptions::fancy_regex().backtrack_limit(1))
                .offline()
                .build(&schema)
                .unwrap(),
        };
        let instance = json!("abc");
        let issues = validator
            .issues(&instance, "fixture.json")
            .collect::<Vec<_>>();
        assert_eq!(issues.len(), 1);
        assert_eq!(issues[0].context["schema_keyword"], "pattern");
        assert_eq!(issues[0].context["schema_path"], "/pattern");
        assert!(issues[0].message.contains("backtracking"));
    }

    #[test]
    fn missing_review_fields_are_structured_errors_without_relaxing_validation() {
        for (category, root) in [
            (TidasCategory::Processes, "processDataSet"),
            (TidasCategory::Lifecyclemodels, "lifeCycleModelDataSet"),
        ] {
            let validator = SchemaCatalog::load().unwrap().validator(category).unwrap();
            let document = json!({root: {"modellingAndValidation": {}}});
            let issues = validator
                .issues(&document, "fixture.json")
                .collect::<Vec<_>>();
            for field in ["validation", "complianceDeclarations"] {
                let issue = issues
                    .iter()
                    .find(|issue| issue.context.get("required_property") == Some(&json!(field)))
                    .unwrap();
                assert_eq!(issue.location, format!("{root}/modellingAndValidation"));
                assert_eq!(issue.context["schema_keyword"], "required");
                assert_eq!(serde_json::to_value(issue).unwrap()["severity"], "error");
            }
        }
    }

    #[test]
    fn oversized_schema_instances_emit_bounded_diagnostics() {
        let validator = SchemaCatalog::load()
            .unwrap()
            .validator(TidasCategory::Sources)
            .unwrap();
        let oversized = "数".repeat(1024 * 1024);
        let document = Value::String(oversized.clone());
        let issue = validator
            .issues(&document, "sources/oversized.json")
            .next()
            .unwrap();

        assert!(issue.message.len() <= MAX_SCHEMA_MESSAGE_BYTES);
        assert!(!issue.message.contains(&oversized));
        assert_eq!(issue.context["schema_keyword"], "type");
        assert_eq!(issue.context["instance_type"], "string");
        assert_eq!(
            issue.context["instance_byte_length"],
            Value::from(oversized.len() as u64)
        );
        assert_eq!(issue.context["instance_preview_truncated"], true);
        assert_eq!(
            issue.context["instance_preview_sha256"],
            sha256_hex(oversized.as_bytes())
        );
    }

    #[test]
    fn english_and_chinese_flow_schemas_share_the_type_aware_name_contract() {
        let fixtures: Value = serde_json::from_str(include_str!(
            "../tests/fixtures/flow-name-schema-v1/cases.json"
        ))
        .unwrap();
        let template: Value = serde_json::from_str(include_str!(
            "../tests/fixtures/flow-name-schema-v1/template.json"
        ))
        .unwrap();
        assert_eq!(
            fixtures["schema_version"],
            "tidas.flow-name-schema-fixtures.v1"
        );
        for (language, catalog) in [
            ("en", SchemaCatalog::load().unwrap()),
            ("zh", schema_catalog("assets/tidas/schemas_zh/")),
        ] {
            let validator = catalog.validator(TidasCategory::Flows).unwrap();
            for case in fixtures["cases"].as_array().unwrap() {
                let mut document = template.clone();
                document["flowDataSet"]["flowInformation"]["dataSetInformation"]["name"] =
                    case["flow_name"].clone();
                document["flowDataSet"]["modellingAndValidation"]["LCIMethod"]["typeOfDataSet"] =
                    case["flow_type"].clone();
                let issues = validator
                    .issues(&document, "flows/fixture.json")
                    .collect::<Vec<_>>();
                assert_eq!(
                    issues.is_empty(),
                    case["valid"].as_bool().unwrap(),
                    "{language} case {}: {}",
                    case["name"].as_str().unwrap(),
                    json!(issues),
                );
            }
        }
    }

    #[test]
    fn source_digital_file_accepts_opaque_relative_locator_in_both_languages() {
        for catalog in [
            SchemaCatalog::load().unwrap(),
            schema_catalog("assets/tidas/schemas_zh/"),
        ] {
            let field_schema = catalog.schemas["tidas_sources.json"]
                .pointer("/properties/sourceDataSet/properties/sourceInformation/properties/dataSetInformation/properties/referenceToDigitalFile")
                .unwrap()
                .clone();
            let validator = jsonschema::draft7::new(&field_schema).unwrap();
            assert!(validator.is_valid(&serde_json::json!({
                "@uri": "../external_docs/report.jpg"
            })));
            assert!(validator.is_valid(&serde_json::json!([
                {"@uri": "../external_docs/report.jpg"},
                {"@uri": "https://example.test/report.pdf"}
            ])));
        }
    }

    #[test]
    fn complete_review_report_is_optional_but_validated_when_supplied() {
        let localized = json!({"@xml:lang": "en", "#text": "Reviewed documentation"});
        let reference = |kind: &str, id: &str, folder: &str| {
            json!({
                "@type": kind,
                "@refObjectId": id,
                "@version": "01.00.000",
                "@uri": format!("../{folder}/{id}.xml"),
                "common:shortDescription": localized.clone(),
            })
        };
        for catalog in [
            SchemaCatalog::load().unwrap(),
            schema_catalog("assets/tidas/schemas_zh/"),
        ] {
            for (filename, root, scope_method) in [
                ("tidas_processes.json", "processDataSet", "Documentation"),
                (
                    "tidas_lciamethods.json",
                    "LCIAMethodDataSet",
                    "Expert judgement",
                ),
            ] {
                let mut review = catalog.schemas[filename]
                    .pointer(&format!(
                        "/properties/{root}/properties/modellingAndValidation/properties/validation/properties/review"
                    ))
                    .unwrap()
                    .clone();
                review["$id"] = Value::String(format!("{SCHEMA_BASE_URI}{filename}"));
                if let Some(definitions) = catalog.schemas[filename].get("$defs") {
                    review["$defs"] = definitions.clone();
                }
                let resources = catalog
                    .schemas
                    .iter()
                    .map(|(name, schema)| (format!("{SCHEMA_BASE_URI}{name}"), schema.clone()));
                let registry = Registry::new()
                    .extend(resources)
                    .unwrap()
                    .prepare()
                    .unwrap();
                let validator = jsonschema::draft7::options()
                    .with_registry(&registry)
                    .offline()
                    .build(&review)
                    .unwrap();
                let completed = json!({
                    "@type": "Independent external review",
                    "common:scope": {
                        "@name": "Documentation",
                        "common:method": {"@name": scope_method},
                    },
                    "common:reviewDetails": localized.clone(),
                    "common:referenceToNameOfReviewerAndInstitution": reference(
                        "contact data set",
                        "11111111-1111-1111-1111-111111111111",
                        "contacts",
                    ),
                });
                assert!(
                    validator.is_valid(&completed),
                    "{filename} must allow an omitted report reference"
                );
                let mut valid = completed.clone();
                valid["common:referenceToCompleteReviewReport"] = reference(
                    "source data set",
                    "22222222-2222-2222-2222-222222222222",
                    "sources",
                );
                assert!(
                    validator.is_valid(&valid),
                    "{filename} must allow a valid report reference"
                );
                let mut incomplete = completed.clone();
                incomplete["common:referenceToCompleteReviewReport"] = json!({
                    "@refObjectId": "22222222-2222-2222-2222-222222222222"
                });
                assert!(
                    !validator.is_valid(&incomplete),
                    "{filename} must reject an incomplete report reference"
                );
                assert!(
                    !validator.is_valid(&json!({"@type": "Independent external review"})),
                    "{filename} must retain the other completed-review requirements"
                );
            }

            let lifecycle = &catalog.schemas["tidas_lifecyclemodels.json"];
            let serialized = serde_json::to_string(lifecycle).unwrap();
            assert!(serialized.contains("common:referenceToCompleteReviewReport"));
            assert!(
                !lifecycle_required_arrays(lifecycle).iter().any(|required| {
                    required
                        .iter()
                        .any(|value| value == "common:referenceToCompleteReviewReport")
                })
            );
        }
    }

    fn lifecycle_required_arrays(value: &Value) -> Vec<Vec<String>> {
        let mut found = Vec::new();
        match value {
            Value::Object(object) => {
                if let Some(required) = object.get("required").and_then(Value::as_array) {
                    found.push(
                        required
                            .iter()
                            .filter_map(Value::as_str)
                            .map(str::to_owned)
                            .collect(),
                    );
                }
                for child in object.values() {
                    found.extend(lifecycle_required_arrays(child));
                }
            }
            Value::Array(array) => {
                for child in array {
                    found.extend(lifecycle_required_arrays(child));
                }
            }
            _ => {}
        }
        found
    }

    fn schema_catalog(prefix: &str) -> SchemaCatalog {
        let schemas = bundled_assets()
            .into_iter()
            .filter_map(|asset| {
                let filename = asset.path.strip_prefix(prefix)?;
                let mut schema: Value = serde_json::from_slice(asset.bytes).unwrap();
                schema.as_object_mut().unwrap().insert(
                    "$id".to_owned(),
                    Value::String(format!("{SCHEMA_BASE_URI}{filename}")),
                );
                Some((filename.to_owned(), schema))
            })
            .collect::<BTreeMap<_, _>>();
        assert!(!schemas.is_empty());
        SchemaCatalog::from_schemas(schemas)
    }
}

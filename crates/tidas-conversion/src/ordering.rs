use std::collections::{BTreeMap, BTreeSet};
use std::sync::OnceLock;

use quick_xml::events::{BytesStart, Event};
use quick_xml::{Reader, XmlVersion};
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};
use tidas_assets::{AssetKind, bundled_assets};

use crate::ConversionError;

const EILCD_SCHEMA_PREFIX: &str = "assets/eilcd/schemas/";
const COMMON_NS: &str = "http://lca.jrc.it/ILCD/Common";
pub const MAX_REPORTED_UNSUPPORTED_ELEMENTS: usize = 200;

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct UnsupportedElementV1 {
    pub path: String,
    pub element: String,
}

#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct OrderingDiagnostics {
    pub unsupported_elements: Vec<UnsupportedElementV1>,
    pub unsupported_element_count: u64,
}

impl OrderingDiagnostics {
    fn record(&mut self, path: &str, element: &str) {
        self.unsupported_element_count += 1;
        if self.unsupported_elements.len() < MAX_REPORTED_UNSUPPORTED_ELEMENTS {
            self.unsupported_elements.push(UnsupportedElementV1 {
                path: path.to_owned(),
                element: element.to_owned(),
            });
        }
    }

    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.unsupported_element_count == 0
    }

    #[must_use]
    pub fn truncated(&self) -> bool {
        self.unsupported_element_count
            > u64::try_from(self.unsupported_elements.len()).unwrap_or(u64::MAX)
    }
}

#[derive(Clone, Debug, Eq, Ord, PartialEq, PartialOrd)]
struct QName {
    namespace: String,
    local: String,
}

#[derive(Clone, Debug)]
struct XsdNode {
    name: String,
    attributes: BTreeMap<String, String>,
    children: Vec<XsdNode>,
}

struct SchemaDocument {
    target_namespace: String,
    namespaces: BTreeMap<String, String>,
    root: XsdNode,
}

type ChildSpec<'a> = (String, QName, &'a XsdNode, &'a BTreeMap<String, String>);

#[derive(Clone, Debug, Default)]
struct CompiledModel {
    children: Vec<(String, usize)>,
    allows_any: bool,
}

#[derive(Clone, Debug, Eq, Ord, PartialEq, PartialOrd)]
enum ModelCacheKey {
    GlobalElement(QName),
    ComplexType(QName),
}

struct SchemaCompiler {
    elements: BTreeMap<QName, (XsdNode, BTreeMap<String, String>)>,
    complex_types: BTreeMap<QName, (XsdNode, BTreeMap<String, String>)>,
    groups: BTreeMap<QName, (XsdNode, BTreeMap<String, String>)>,
    models: Vec<CompiledModel>,
    cache: BTreeMap<ModelCacheKey, usize>,
}

const EMPTY_MODEL_ID: usize = 0;

static BUNDLED_ORDERER: OnceLock<IlcdSchemaOrderer> = OnceLock::new();

/// Orders TIDAS JSON members according to the target eILCD XSD content model.
/// JSON object order is not semantic, while XML children must obey `xs:sequence`.
pub struct IlcdSchemaOrderer {
    roots: BTreeMap<String, Result<usize, ConversionErrorKind>>,
    models: Vec<CompiledModel>,
}

#[derive(Clone, Debug)]
enum ConversionErrorKind {
    Missing(String),
    Reference(String),
    Cycle(String),
}

impl ConversionErrorKind {
    fn to_error(&self) -> ConversionError {
        match self {
            Self::Missing(name) => ConversionError::OrderingSchemaMissing(name.clone()),
            Self::Reference(name) => ConversionError::OrderingSchemaReference(name.clone()),
            Self::Cycle(name) => ConversionError::OrderingSchemaCycle(name.clone()),
        }
    }
}

impl IlcdSchemaOrderer {
    pub(crate) fn bundled() -> Result<&'static Self, ConversionError> {
        if let Some(orderer) = BUNDLED_ORDERER.get() {
            return Ok(orderer);
        }
        let loaded = Self::from_bundled_assets()?;
        Ok(BUNDLED_ORDERER.get_or_init(|| loaded))
    }

    pub fn from_bundled_assets() -> Result<Self, ConversionError> {
        let documents = bundled_assets()
            .into_iter()
            .filter(|asset| {
                asset.kind == AssetKind::Xsd && asset.path.starts_with(EILCD_SCHEMA_PREFIX)
            })
            .map(|asset| parse_schema(&asset.path, asset.bytes))
            .collect::<Result<Vec<_>, _>>()?;
        let mut compiler = SchemaCompiler {
            elements: BTreeMap::new(),
            complex_types: BTreeMap::new(),
            groups: BTreeMap::new(),
            models: vec![CompiledModel::default()],
            cache: BTreeMap::new(),
        };
        for document in documents {
            for node in &document.root.children {
                let Some(name) = node.attributes.get("name") else {
                    continue;
                };
                let key = QName {
                    namespace: document.target_namespace.clone(),
                    local: name.clone(),
                };
                let entry = (node.clone(), document.namespaces.clone());
                match node.name.as_str() {
                    "element" => {
                        compiler.elements.insert(key, entry);
                    }
                    "complexType" => {
                        compiler.complex_types.insert(key, entry);
                    }
                    "group" => {
                        compiler.groups.insert(key, entry);
                    }
                    _ => {}
                }
            }
        }
        let mut local_counts: BTreeMap<String, Vec<QName>> = BTreeMap::new();
        for qname in compiler.elements.keys() {
            local_counts
                .entry(qname.local.clone())
                .or_default()
                .push(qname.clone());
        }
        let mut roots = BTreeMap::new();
        for (local, qnames) in local_counts {
            if qnames.len() == 1 {
                let root_model =
                    match compiler.compile_global_element(&qnames[0], &mut BTreeSet::new()) {
                        Ok(model_id) => Ok(model_id),
                        Err(ConversionError::OrderingSchemaReference(reference)) => {
                            Err(ConversionErrorKind::Reference(reference))
                        }
                        Err(ConversionError::OrderingSchemaCycle(cycle)) => {
                            Err(ConversionErrorKind::Cycle(cycle))
                        }
                        Err(other) => return Err(other),
                    };
                roots.insert(local, root_model);
            } else {
                roots.insert(local.clone(), Err(ConversionErrorKind::Missing(local)));
            }
        }
        Ok(Self {
            roots,
            models: compiler.models,
        })
    }

    pub fn order_document(
        &self,
        document: &Value,
        category: &str,
    ) -> Result<Value, ConversionError> {
        self.order_document_reporting(document, category)
            .map(|(ordered, _)| ordered)
    }

    pub fn order_document_reporting(
        &self,
        document: &Value,
        _category: &str,
    ) -> Result<(Value, OrderingDiagnostics), ConversionError> {
        let object = document
            .as_object()
            .ok_or_else(|| ConversionError::OrderingSchemaMissing("JSON root object".to_owned()))?;
        if object.len() != 1 {
            return Err(ConversionError::OrderingSchemaMissing(format!(
                "single dataset root, found {}",
                object.len()
            )));
        }
        let (root_name, value) = object.iter().next().expect("one root member");
        let model_id = match self.roots.get(root_name) {
            Some(Ok(model_id)) => *model_id,
            Some(Err(kind)) => return Err(kind.to_error()),
            None => return Err(ConversionError::OrderingSchemaMissing(root_name.clone())),
        };
        let mut diagnostics = OrderingDiagnostics::default();
        let mut ordered = Map::new();
        ordered.insert(
            root_name.clone(),
            self.order_element(value, model_id, root_name, &mut diagnostics),
        );
        Ok((Value::Object(ordered), diagnostics))
    }

    fn order_element(
        &self,
        value: &Value,
        model_id: usize,
        path: &str,
        diagnostics: &mut OrderingDiagnostics,
    ) -> Value {
        if let Value::Array(items) = value {
            return Value::Array(
                items
                    .iter()
                    .map(|item| self.order_element(item, model_id, path, diagnostics))
                    .collect(),
            );
        }
        let Value::Object(object) = value else {
            return value.clone();
        };
        let model = &self.models[model_id];
        let mut ordered = Map::new();
        for (key, child_model_id) in &model.children {
            if let Some(child_value) = object.get(key) {
                ordered.insert(
                    key.clone(),
                    self.order_element(
                        child_value,
                        *child_model_id,
                        &format!("{path}/{key}"),
                        diagnostics,
                    ),
                );
            }
        }
        let mut remaining = Vec::new();
        for name in object.keys() {
            if ordered.contains_key(name) || name.starts_with('@') || name.starts_with('#') {
                continue;
            }
            remaining.push(name.clone());
            if !model.allows_any {
                diagnostics.record(path, name);
            }
        }
        remaining.sort();
        for name in remaining {
            ordered.insert(name.clone(), object[&name].clone());
        }
        for name in object.keys() {
            if name.starts_with('@') || name.starts_with('#') {
                ordered.insert(name.clone(), object[name].clone());
            }
        }
        Value::Object(ordered)
    }
}

impl SchemaCompiler {
    fn compile_global_element(
        &mut self,
        qname: &QName,
        resolving: &mut BTreeSet<QName>,
    ) -> Result<usize, ConversionError> {
        let cache_key = ModelCacheKey::GlobalElement(qname.clone());
        if let Some(&id) = self.cache.get(&cache_key) {
            return Ok(id);
        }
        if !resolving.insert(qname.clone()) {
            return Err(ConversionError::OrderingSchemaCycle(format!(
                "{}:{}",
                qname.namespace, qname.local
            )));
        }
        let (element, namespaces) = self
            .elements
            .get(qname)
            .cloned()
            .ok_or_else(|| ConversionError::OrderingSchemaReference(qname.local.clone()))?;
        let model_id = self.models.len();
        self.models.push(CompiledModel::default());
        self.cache.insert(cache_key, model_id);
        let compiled = self.build_element_model(qname, &element, &namespaces, resolving)?;
        self.models[model_id] = compiled;
        resolving.remove(qname);
        Ok(model_id)
    }

    fn compile_complex_type(&mut self, qname: &QName) -> Result<usize, ConversionError> {
        let cache_key = ModelCacheKey::ComplexType(qname.clone());
        if let Some(&id) = self.cache.get(&cache_key) {
            return Ok(id);
        }
        let Some((complex, namespaces)) = self.complex_types.get(qname).cloned() else {
            return Ok(EMPTY_MODEL_ID);
        };
        let model_id = self.models.len();
        self.models.push(CompiledModel::default());
        self.cache.insert(cache_key, model_id);
        let compiled = self.compile_complex_node(&complex, &namespaces)?;
        self.models[model_id] = compiled;
        Ok(model_id)
    }

    fn compile_element_node(
        &mut self,
        element_name: &QName,
        element: &XsdNode,
        namespaces: &BTreeMap<String, String>,
    ) -> Result<usize, ConversionError> {
        if let Some(reference) = element.attributes.get("ref") {
            let qname = resolve_qname(reference, namespaces, &element_name.namespace)?;
            return self.compile_global_element(&qname, &mut BTreeSet::new());
        }
        if let Some(complex) = child(element, "complexType") {
            let compiled = self.compile_complex_node(complex, namespaces)?;
            let model_id = self.models.len();
            self.models.push(compiled);
            return Ok(model_id);
        }
        if let Some(type_name) = element.attributes.get("type") {
            let qname = resolve_qname(type_name, namespaces, &element_name.namespace)?;
            return self.compile_complex_type(&qname);
        }
        Ok(EMPTY_MODEL_ID)
    }

    fn build_element_model(
        &mut self,
        element_name: &QName,
        element: &XsdNode,
        namespaces: &BTreeMap<String, String>,
        resolving: &mut BTreeSet<QName>,
    ) -> Result<CompiledModel, ConversionError> {
        if let Some(complex) = child(element, "complexType") {
            return self.compile_complex_node(complex, namespaces);
        }
        if let Some(type_name) = element.attributes.get("type") {
            let qname = resolve_qname(type_name, namespaces, &element_name.namespace)?;
            let type_model_id = self.compile_complex_type(&qname)?;
            return Ok(self.models[type_model_id].clone());
        }
        if let Some(reference) = element.attributes.get("ref") {
            let qname = resolve_qname(reference, namespaces, &element_name.namespace)?;
            let target_id = self.compile_global_element(&qname, resolving)?;
            return Ok(self.models[target_id].clone());
        }
        Ok(CompiledModel::default())
    }

    fn compile_complex_node(
        &mut self,
        complex: &XsdNode,
        namespaces: &BTreeMap<String, String>,
    ) -> Result<CompiledModel, ConversionError> {
        let mut raw_children = Vec::new();
        let allows_any = self.collect_complex_particles(complex, namespaces, &mut raw_children)?;
        let owned: Vec<(String, QName, XsdNode, BTreeMap<String, String>)> = raw_children
            .into_iter()
            .map(|(k, q, n, ns)| (k, q, n.clone(), ns.clone()))
            .collect();
        let mut children = Vec::with_capacity(owned.len());
        for (key, child_qname, child_node, child_namespaces) in owned {
            let child_model_id =
                self.compile_element_node(&child_qname, &child_node, &child_namespaces)?;
            children.push((key, child_model_id));
        }
        Ok(CompiledModel {
            children,
            allows_any,
        })
    }

    fn collect_complex_particles<'a>(
        &'a self,
        complex: &'a XsdNode,
        namespaces: &'a BTreeMap<String, String>,
        out: &mut Vec<ChildSpec<'a>>,
    ) -> Result<bool, ConversionError> {
        if let Some(content) = child(complex, "complexContent")
            && let Some(extension) = child(content, "extension")
        {
            let mut allows_any = false;
            if let Some(base) = extension.attributes.get("base") {
                let qname = resolve_qname(base, namespaces, "")?;
                if let Some((base_type, base_namespaces)) = self.complex_types.get(&qname) {
                    allows_any |=
                        self.collect_complex_particles(base_type, base_namespaces, out)?;
                }
            }
            allows_any |= self.collect_particles(extension, namespaces, out)?;
            return Ok(allows_any);
        }
        self.collect_particles(complex, namespaces, out)
    }

    fn collect_particles<'a>(
        &'a self,
        node: &'a XsdNode,
        namespaces: &'a BTreeMap<String, String>,
        out: &mut Vec<ChildSpec<'a>>,
    ) -> Result<bool, ConversionError> {
        let mut allows_any = false;
        for particle in &node.children {
            match particle.name.as_str() {
                "sequence" | "choice" | "all" => {
                    allows_any |= self.collect_particles(particle, namespaces, out)?;
                }
                "group" => {
                    if let Some(reference) = particle.attributes.get("ref") {
                        let qname = resolve_qname(reference, namespaces, "")?;
                        let (group, group_namespaces) =
                            self.groups.get(&qname).ok_or_else(|| {
                                ConversionError::OrderingSchemaReference(reference.clone())
                            })?;
                        allows_any |= self.collect_particles(group, group_namespaces, out)?;
                    }
                }
                "element" => {
                    out.push(self.resolve_element_ref(particle, namespaces)?);
                }
                "any" => allows_any = true,
                _ => {}
            }
        }
        Ok(allows_any)
    }

    fn resolve_element_ref<'a>(
        &'a self,
        element: &'a XsdNode,
        namespaces: &'a BTreeMap<String, String>,
    ) -> Result<ChildSpec<'a>, ConversionError> {
        if let Some(reference) = element.attributes.get("ref") {
            let qname = resolve_qname(reference, namespaces, "")?;
            let (target, target_namespaces) = self
                .elements
                .get(&qname)
                .ok_or_else(|| ConversionError::OrderingSchemaReference(reference.clone()))?;
            return Ok((json_key(&qname), qname, target, target_namespaces));
        }
        let local = element
            .attributes
            .get("name")
            .ok_or_else(|| ConversionError::OrderingSchemaReference("local element".to_owned()))?;
        let qname = QName {
            namespace: namespaces.get("").cloned().unwrap_or_default(),
            local: local.clone(),
        };
        Ok((json_key(&qname), qname, element, namespaces))
    }
}

fn parse_schema(path: &str, bytes: &[u8]) -> Result<SchemaDocument, ConversionError> {
    let mut reader = Reader::from_reader(bytes);
    reader.config_mut().trim_text(true);
    let mut buffer = Vec::new();
    let mut stack: Vec<XsdNode> = Vec::new();
    let mut root = None;
    loop {
        match reader.read_event_into(&mut buffer)? {
            Event::Start(start) => stack.push(parse_node(&start)?),
            Event::Empty(start) => {
                let node = parse_node(&start)?;
                if let Some(parent) = stack.last_mut() {
                    parent.children.push(node);
                }
            }
            Event::End(_) => {
                let node = stack.pop().ok_or(ConversionError::UnmatchedEnd)?;
                if let Some(parent) = stack.last_mut() {
                    parent.children.push(node);
                } else {
                    root = Some(node);
                }
            }
            Event::Eof => break,
            _ => {}
        }
        buffer.clear();
    }
    let root = root.ok_or(ConversionError::MissingRoot)?;
    let target_namespace = root
        .attributes
        .get("targetNamespace")
        .cloned()
        .or_else(|| (path.ends_with("ILCD_Common_Validation.xsd")).then(|| COMMON_NS.to_owned()))
        .ok_or_else(|| ConversionError::OrderingSchemaMissing(path.to_owned()))?;
    let mut namespaces = root
        .attributes
        .iter()
        .filter_map(|(key, value)| {
            key.strip_prefix("xmlns:")
                .map(|prefix| (prefix.to_owned(), value.clone()))
        })
        .collect::<BTreeMap<_, _>>();
    namespaces.insert(String::new(), target_namespace.clone());
    Ok(SchemaDocument {
        target_namespace,
        namespaces,
        root,
    })
}

fn parse_node(start: &BytesStart<'_>) -> Result<XsdNode, ConversionError> {
    let qualified = start.name().into_inner().to_owned();
    let name = qualified
        .rsplit(':')
        .next()
        .unwrap_or(&qualified)
        .to_owned();
    let mut attributes = BTreeMap::new();
    for attribute in start.attributes() {
        let attribute = attribute?;
        let key = attribute.key.into_inner().to_owned();
        let value = attribute
            .normalized_value(XmlVersion::Implicit1_0)?
            .into_owned();
        attributes.insert(key, value);
    }
    Ok(XsdNode {
        name,
        attributes,
        children: Vec::new(),
    })
}

fn child<'a>(node: &'a XsdNode, name: &str) -> Option<&'a XsdNode> {
    node.children.iter().find(|child| child.name == name)
}

fn resolve_qname(
    value: &str,
    namespaces: &BTreeMap<String, String>,
    fallback_namespace: &str,
) -> Result<QName, ConversionError> {
    let (prefix, local) = value.split_once(':').unwrap_or(("", value));
    let namespace = namespaces
        .get(prefix)
        .cloned()
        .or_else(|| (!fallback_namespace.is_empty()).then(|| fallback_namespace.to_owned()))
        .ok_or_else(|| ConversionError::OrderingSchemaReference(value.to_owned()))?;
    Ok(QName {
        namespace,
        local: local.to_owned(),
    })
}

fn json_key(name: &QName) -> String {
    if name.namespace == COMMON_NS {
        format!("common:{}", name.local)
    } else {
        name.local.clone()
    }
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    #[test]
    fn target_elements_missing_from_the_content_model_are_reported() {
        let orderer = IlcdSchemaOrderer::from_bundled_assets().unwrap();
        let document = json!({
            "processDataSet": {
                "exchanges": {
                    "exchange": {
                        "generalComment": {"@xml:lang": "en", "#text": "comment"},
                        "referenceToDataSource": {"@refObjectId": "source"}
                    }
                }
            }
        });
        let (_, diagnostics) = orderer
            .order_document_reporting(&document, "processes")
            .unwrap();
        assert_eq!(diagnostics.unsupported_element_count, 1);
        assert_eq!(
            diagnostics.unsupported_elements[0].element,
            "referenceToDataSource"
        );
        assert!(
            diagnostics.unsupported_elements[0]
                .path
                .ends_with("/exchange")
        );
    }

    #[test]
    fn eilcd_data_source_collection_is_not_reported() {
        let orderer = IlcdSchemaOrderer::from_bundled_assets().unwrap();
        let document = json!({
            "processDataSet": {
                "exchanges": {
                    "exchange": {
                        "referencesToDataSource": {
                            "referenceToDataSource": {"@refObjectId": "source"}
                        }
                    }
                }
            }
        });
        let (sorted_document, diagnostics) = orderer
            .order_document_reporting(&document, "processes")
            .unwrap();
        assert!(diagnostics.is_empty());
        assert!(
            sorted_document
                .pointer("/processDataSet/exchanges/exchange/referencesToDataSource")
                .is_some()
        );
    }
}

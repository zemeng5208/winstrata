//! 计划 040：跨来源共享索引、统一对象画像、检索与关系图。
//!
//! 所有检索、画像与关系图均受 `Core::open_hybrid` 保险库门禁与 `CollectionScope` 授权范围约束，
//! 显式暴露来源、置信度、证据与缺失来源状态（`REQ-18.01`、`REQ-26.02`）。

use std::collections::{BTreeMap, BTreeSet, VecDeque};
use std::fs;
use std::io;
use std::path::Path;
use std::time::Instant;

use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};
use winstrata_protocols::{Attribution, Completeness, Event, Id, Record};

use crate::hybrid::{EventFilter, IndexedEvent};
use crate::{CollectionScope, Core, Hybrid, ObjectRecord, drive_path};

mod history;
pub(crate) use history::HistorySession;
pub use history::{HistoryDetail, HistoryEvents, HistoryPage, HistoryStep, PulseHistoryPage};

const EXPECTED_SOURCES: &[&str] = &[
    "strata.apps",
    "strata.process",
    "strata.net",
    "strata.trust",
    "strata.security",
    "strata.update",
    "strata.snapshot",
];

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct SearchQuery {
    pub text: String,
    #[serde(default)]
    pub kinds: Vec<String>,
    #[serde(default)]
    pub sources: Vec<String>,
    #[serde(default)]
    pub min_unix_ns: Option<i64>,
    #[serde(default)]
    pub max_unix_ns: Option<i64>,
    #[serde(default)]
    pub limit: usize,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Provenance {
    pub source: String,
    pub confidence: String,
    pub evidence: String,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct SearchHit {
    pub id: String,
    pub kind: String,
    pub label: String,
    pub matched_fields: Vec<String>,
    pub sources: Vec<String>,
    pub provenance: Provenance,
    pub relation_count: usize,
    pub event_count: usize,
    #[serde(default)]
    pub ambiguous_device: bool,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct SearchResult {
    pub query: String,
    pub hits: Vec<SearchHit>,
    pub total_scanned: usize,
    pub elapsed_us: u64,
    pub scope_filtered: usize,
    pub unauthorized_excluded: usize,
    pub missing_sources: Vec<String>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct RelationEdge {
    pub from: String,
    pub kind: String,
    pub to: String,
    pub direction: String,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct ProfileEvent {
    pub source: String,
    pub event_type: String,
    pub unix_ns: i64,
    pub attribution: String,
    pub evidence: String,
    pub completeness: String,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct ObjectProfile {
    pub id: String,
    pub kind: String,
    pub label: String,
    pub attributes: Map<String, Value>,
    pub sources: Vec<String>,
    pub provenance: Vec<Provenance>,
    pub relations: Vec<RelationEdge>,
    pub recent_events: Vec<ProfileEvent>,
    #[serde(default)]
    pub ambiguous_device: bool,
    pub missing_sources: Vec<String>,
    pub elapsed_us: u64,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct GraphNode {
    pub id: String,
    pub kind: String,
    pub label: String,
    pub depth: usize,
    pub sources: Vec<String>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct RelationGraph {
    pub root_id: String,
    pub max_depth: usize,
    pub nodes: Vec<GraphNode>,
    pub edges: Vec<RelationEdge>,
    pub truncated: bool,
    pub unauthorized_excluded: usize,
    pub elapsed_us: u64,
}

#[derive(PartialEq, Eq)]
struct SearchScope {
    user: String,
    selected: CollectionScope,
    resolved: CollectionScope,
}

impl SearchScope {
    fn current(core: &mut Core) -> io::Result<Self> {
        let selected = core.onboarding()?.scope;
        selected.validate()?;
        let mut resolved = selected.clone();
        resolved.roots = selected
            .roots
            .iter()
            .filter_map(|root| fs::canonicalize(root).ok().map(|p| drive_path(&p)))
            .collect();
        Ok(Self {
            user: core.current_user().to_owned(),
            selected,
            resolved,
        })
    }

    fn allows(&self, obj: &ObjectRecord) -> bool {
        let kind = obj.kind.as_str();
        let text = |key| obj.body.get(key).and_then(Value::as_str);
        if kind == "process" {
            let name = text("name").unwrap_or("");
            let image = text("image").or_else(|| text("path"));
            if !self.selected.admits_process(name, image)
                || !image.is_some_and(|s| self.allows_path(Path::new(s), false))
            {
                return false;
            }
        }
        if matches!(kind, "application" | "software")
            && !self.selected.software.is_empty()
            && !self.selected.admits_software(&object_label(obj))
        {
            return false;
        }
        if matches!(kind, "registry" | "registry-key")
            && !text("subkey")
                .or_else(|| text("key"))
                .is_some_and(|key| self.selected.admits_registry(key, Some(&self.user)))
        {
            return false;
        }
        if matches!(kind, "network" | "network-flow")
            && obj.body.contains_key("interface")
            && !text("interface").is_some_and(|name| self.selected.admits_interface(name))
        {
            return false;
        }
        let Some(value) = obj.body.get("path") else {
            return true;
        };
        let Some(path) = value.as_str().map(Path::new) else {
            return false;
        };
        self.allows_path(path, true)
    }

    fn allows_path(&self, path: &Path, check_extension: bool) -> bool {
        // 空范围不会授予全部文件权限。进程映像使用原有进程范围规则，文件仍须检查扩展名。
        let admits = |scope: &CollectionScope, path: &Path| {
            if check_extension {
                scope.admits_file(path)
            } else {
                scope.admits_directory(path)
            }
        };
        if !admits(&self.selected, path) {
            return false;
        }
        match fs::canonicalize(path) {
            Ok(canonical) => admits(&self.resolved, &drive_path(&canonical)),
            // 已删除对象仍可查看历史。已存在的父目录不能经链接离开选择范围。
            Err(error) if error.kind() == io::ErrorKind::NotFound => {
                for parent in path.ancestors().skip(1) {
                    match fs::canonicalize(parent) {
                        Ok(dir) => return self.resolved.admits_directory(&drive_path(&dir)),
                        Err(error) if error.kind() == io::ErrorKind::NotFound => continue,
                        Err(_) => return false,
                    }
                }
                false
            }
            Err(_) => false,
        }
    }
}

fn object_label(obj: &ObjectRecord) -> String {
    for key in ["name", "display_name", "title", "path"] {
        if let Some(s) = obj.body.get(key).and_then(Value::as_str)
            && !s.is_empty()
        {
            return s.to_owned();
        }
    }
    obj.id.as_str().to_owned()
}

fn object_provenance(obj: &ObjectRecord) -> Provenance {
    let source = obj
        .body
        .get("source")
        .and_then(Value::as_str)
        .unwrap_or("core.hybrid")
        .to_owned();
    let confidence = obj
        .body
        .get("confidence")
        .and_then(Value::as_str)
        .unwrap_or(
            if obj.kind.as_str() == "baseline"
                && obj.body.get("label").and_then(Value::as_str) == Some("reconstructed")
            {
                "reconstructed"
            } else {
                "unknown"
            },
        )
        .to_owned();
    let evidence = obj
        .body
        .get("evidence")
        .and_then(Value::as_str)
        .unwrap_or(obj.id.as_str())
        .to_owned();
    Provenance {
        source,
        confidence,
        evidence,
    }
}

fn extract_event_meta(ev: &Event) -> Option<(String, ProfileEvent)> {
    let provider = ev.source.provider.as_str().to_owned();
    let unix_ns = ev.time.unix_ns.get();
    match &ev.record {
        Record::Observation {
            event_type,
            subject,
            attribution,
            completeness,
            ..
        } => {
            let subj_id = subject.as_ref()?.id.as_str().to_owned();
            let (attr_kind, evidence) = match attribution {
                Attribution::Observed { evidence } => ("observed", evidence.as_str().to_owned()),
                Attribution::Inferred { evidence } => ("inferred", evidence.as_str().to_owned()),
                Attribution::Unknown => ("unknown", "unknown".to_owned()),
            };
            let comp = match completeness {
                Completeness::Complete => "complete".to_owned(),
                Completeness::Partial { reason } => format!("partial:{}", reason.as_str()),
            };
            Some((
                subj_id,
                ProfileEvent {
                    source: provider,
                    event_type: event_type.as_str().to_owned(),
                    unix_ns,
                    attribution: attr_kind.to_owned(),
                    evidence,
                    completeness: comp,
                },
            ))
        }
        _ => None,
    }
}

impl SearchQuery {
    fn page_size(&self) -> usize {
        if self.limit == 0 {
            32
        } else {
            self.limit.min(100)
        }
    }

    fn range(&self) -> io::Result<(i64, i64)> {
        let min = self.min_unix_ns.unwrap_or(i64::MIN);
        let max = self.max_unix_ns.unwrap_or(i64::MAX);
        if min > max {
            return Err(io::Error::new(
                io::ErrorKind::InvalidInput,
                "event time range is reversed",
            ));
        }
        Ok((min, max))
    }
}

fn match_fields(obj: &ObjectRecord, needle: &str, event_match: bool) -> Vec<String> {
    if needle.is_empty() {
        return vec!["all".to_owned()];
    }
    let mut fields = Vec::new();
    if obj.id.as_str().to_ascii_lowercase().contains(needle) {
        fields.push("id".to_owned());
    }
    if obj.kind.as_str().to_ascii_lowercase().contains(needle) {
        fields.push("kind".to_owned());
    }
    for (key, value) in &obj.body {
        let text = match value {
            Value::String(s) => s.to_lowercase(),
            other => other.to_string().to_lowercase(),
        };
        if text.contains(needle) {
            fields.push(key.clone());
        }
    }
    if event_match {
        fields.push("events".to_owned());
    }
    fields
}

impl Core {
    /// 跨已授权来源检索对象与关联事件，强制核验保险库解锁与采集范围，并汇报耗时与缺失来源。
    pub fn search_index(&mut self, query: &SearchQuery) -> io::Result<SearchResult> {
        let start = Instant::now();
        let hybrid = self.open_hybrid()?;
        let scope = SearchScope::current(self)?;
        let view = SearchView {
            hybrid: &hybrid,
            scope: &scope,
        };
        Ok(view.search(query, None, false, start)?.0)
    }

    /// 构建单一对象的跨来源共享画像（含来源置信度、入/出边关系、近期事件及缺失来源清单）。
    pub fn object_profile(&mut self, id: &str) -> io::Result<Option<ObjectProfile>> {
        let start = Instant::now();
        let hybrid = self.open_hybrid()?;
        let scope = SearchScope::current(self)?;
        SearchView {
            hybrid: &hybrid,
            scope: &scope,
        }
        .profile(id, start)
    }

    /// 从指定对象出发执行有界广度优先遍历，生成跨来源对象关系图（最大深度 3、最多 128 节点）。
    pub fn relation_graph(&mut self, root_id: &str, max_depth: usize) -> io::Result<RelationGraph> {
        let start = Instant::now();
        let hybrid = self.open_hybrid()?;
        let scope = SearchScope::current(self)?;
        SearchView {
            hybrid: &hybrid,
            scope: &scope,
        }
        .graph(root_id, max_depth, start)
    }
}

struct SearchView<'a> {
    hybrid: &'a Hybrid,
    scope: &'a SearchScope,
}

#[derive(Default)]
struct Matches<'a> {
    device: Option<&'a str>,
    ambiguous_device: bool,
    count: usize,
    providers: BTreeSet<&'a str>,
    text: bool,
}

impl SearchView<'_> {
    fn search(
        &self,
        query: &SearchQuery,
        bound: Option<&str>,
        backwards: bool,
        start: Instant,
    ) -> io::Result<(SearchResult, bool)> {
        let hybrid = self.hybrid;
        let needle = query.text.trim().to_lowercase();
        let limit = query.page_size();
        let (min_ns, max_ns) = query.range()?;
        let mut reader = hybrid.query_reader();
        let mut observed_sources = BTreeSet::new();
        let mut total_scanned = 0;
        let mut hits = Vec::new();
        let mut scope_filtered = 0;
        let mut unauthorized_excluded = 0;
        let mut more = false;
        let mut edge = bound;

        // 只按块借用有序对象键。每次读取一个正文，关联事件只累计计数、来源和命中。
        const BLOCK: usize = 1024;
        'blocks: loop {
            let ids = hybrid.object_ids(edge, backwards, BLOCK);
            let (Some(&first), Some(&last)) = (ids.first(), ids.last()) else {
                break;
            };
            edge = Some(last);
            let mut matching = BTreeMap::<&str, Matches<'_>>::new();
            for event in hybrid.observations(first.min(last), first.max(last)) {
                let summary = matching.entry(event.subject).or_default();
                // 时间和来源筛选不能把跨设备歧义变成看似唯一的归属。
                if summary.ambiguous_device {
                    continue;
                }
                if summary.device.is_some_and(|first| first != event.device) {
                    *summary = Matches {
                        ambiguous_device: true,
                        ..Matches::default()
                    };
                    continue;
                }
                summary.device = Some(event.device);
                if !(min_ns..=max_ns).contains(&event.position.time()) {
                    continue;
                }
                summary.count += 1;
                summary.providers.insert(event.provider);
                if !needle.is_empty() && !summary.text {
                    summary.text = event.provider.to_ascii_lowercase().contains(&needle)
                        || matches!(reader.observation(event)?.record,
                            Record::Observation { event_type, .. }
                                if event_type.as_str().to_ascii_lowercase().contains(&needle));
                }
            }
            for &id in &ids {
                let obj = reader
                    .object(id)?
                    .ok_or_else(|| io::Error::other("missing indexed object"))?;
                total_scanned += 1;
                if !self.scope.allows(&obj) {
                    unauthorized_excluded += 1;
                    continue;
                }
                let prov = object_provenance(&obj);
                let events = matching.remove(id).unwrap_or_default();
                let mut obj_sources: BTreeSet<String> =
                    events.providers.into_iter().map(str::to_owned).collect();
                obj_sources.insert(prov.source.clone());
                for source in &obj_sources {
                    if let Some(name) = EXPECTED_SOURCES.iter().find(|&&s| s == source.as_str()) {
                        observed_sources.insert(*name);
                    }
                }
                if (!query.kinds.is_empty()
                    && !query
                        .kinds
                        .iter()
                        .any(|k| k.eq_ignore_ascii_case(obj.kind.as_str())))
                    || (!query.sources.is_empty()
                        && !query
                            .sources
                            .iter()
                            .any(|s| obj_sources.iter().any(|os| os.eq_ignore_ascii_case(s))))
                {
                    scope_filtered += 1;
                    continue;
                }
                let matched_fields = match_fields(&obj, &needle, events.text);
                if matched_fields.is_empty() {
                    continue;
                }
                if hits.len() == limit {
                    more = true;
                    break 'blocks;
                }
                let relation_count = self.relations(&obj)?.len();
                hits.push(SearchHit {
                    id: id.to_owned(),
                    kind: obj.kind.as_str().to_owned(),
                    label: object_label(&obj),
                    matched_fields,
                    sources: obj_sources.into_iter().collect(),
                    provenance: prov,
                    relation_count,
                    event_count: events.count,
                    ambiguous_device: events.ambiguous_device,
                });
            }
            if ids.len() < BLOCK {
                break;
            }
        }
        if backwards {
            hits.reverse();
        }

        let missing_sources = EXPECTED_SOURCES
            .iter()
            .filter(|s| !observed_sources.contains(**s))
            .map(|s| (*s).to_owned())
            .collect();

        Ok((
            SearchResult {
                query: query.text.clone(),
                hits,
                total_scanned,
                elapsed_us: start.elapsed().as_micros().min(u64::MAX as u128) as u64,
                scope_filtered,
                unauthorized_excluded,
                missing_sources,
            },
            more,
        ))
    }

    fn relations(&self, obj: &ObjectRecord) -> io::Result<Vec<RelationEdge>> {
        let hybrid = self.hybrid;
        let raw_rels = hybrid.relations_involving(&obj.id)?;
        let mut relations = Vec::new();
        for r in raw_rels {
            let direction = if r.from == obj.id { "out" } else { "in" };
            let peer_id = if direction == "out" { &r.to } else { &r.from };
            if let Some(peer) = hybrid.get_object(peer_id)?
                && !self.scope.allows(&peer)
            {
                continue;
            }
            relations.push(RelationEdge {
                from: r.from.as_str().to_owned(),
                kind: r.kind.as_str().to_owned(),
                to: r.to.as_str().to_owned(),
                direction: direction.to_owned(),
            });
        }

        Ok(relations)
    }

    fn authorized(&self, id: &str) -> io::Result<Option<ObjectRecord>> {
        let hybrid = self.hybrid;
        let obj_id = Id::new(id)
            .map_err(|_| io::Error::new(io::ErrorKind::InvalidInput, "invalid object id"))?;
        let Some(obj) = hybrid.get_object(&obj_id)? else {
            return Ok(None);
        };
        if !self.scope.allows(&obj) {
            return Err(io::Error::new(
                io::ErrorKind::PermissionDenied,
                "object is outside authorized collection scope",
            ));
        }
        Ok(Some(obj))
    }

    fn profile(&self, id: &str, start: Instant) -> io::Result<Option<ObjectProfile>> {
        let hybrid = self.hybrid;
        let Some(obj) = self.authorized(id)? else {
            return Ok(None);
        };
        let base_prov = object_provenance(&obj);
        let mut sources: BTreeSet<String> = BTreeSet::new();
        sources.insert(base_prov.source.clone());
        let mut provenance = vec![base_prov];

        let mut earliest = BTreeMap::<&str, IndexedEvent<'_>>::new();
        let ambiguous_device = hybrid.ambiguous_subject(id);
        for event in hybrid.observations(id, id) {
            if ambiguous_device {
                break;
            }
            let entry = earliest.entry(event.provider).or_insert(event);
            if event.position < entry.position {
                *entry = event;
            }
        }
        let mut earliest: Vec<_> = earliest.into_values().collect();
        earliest.sort_unstable_by_key(|e| e.position);
        let mut reader = hybrid.query_reader();
        for event in earliest {
            if sources.insert(event.provider.to_owned())
                && let Some((_, pe)) = extract_event_meta(&reader.observation(event)?)
            {
                provenance.push(Provenance {
                    source: pe.source,
                    confidence: pe.attribution,
                    evidence: pe.evidence,
                });
            }
        }
        let recent_events = hybrid
            .event_window(i64::MIN, i64::MAX, 64, EventFilter::Subject(id), None, true)?
            .events
            .iter()
            .filter_map(extract_event_meta)
            .map(|(_, pe)| pe)
            .collect();
        let relations = self.relations(&obj)?;
        let missing_sources = EXPECTED_SOURCES
            .iter()
            .filter(|s| !sources.contains(**s))
            .map(|s| (*s).to_owned())
            .collect();

        Ok(Some(ObjectProfile {
            id: obj.id.as_str().to_owned(),
            kind: obj.kind.as_str().to_owned(),
            label: object_label(&obj),
            attributes: obj.body,
            sources: sources.into_iter().collect(),
            provenance,
            relations,
            recent_events,
            ambiguous_device,
            missing_sources,
            elapsed_us: start.elapsed().as_micros().min(u64::MAX as u128) as u64,
        }))
    }

    fn graph(&self, root_id: &str, max_depth: usize, start: Instant) -> io::Result<RelationGraph> {
        let hybrid = self.hybrid;
        let depth_cap = max_depth.clamp(1, 3);
        let root = Id::new(root_id)
            .map_err(|_| io::Error::new(io::ErrorKind::InvalidInput, "invalid root id"))?;

        let mut visited: BTreeSet<String> = BTreeSet::new();
        let mut edge_keys: BTreeSet<(String, String, String)> = BTreeSet::new();
        let mut nodes: Vec<GraphNode> = Vec::new();
        let mut edges: Vec<RelationEdge> = Vec::new();
        let mut queue: VecDeque<(Id, usize)> = VecDeque::new();
        let mut truncated = false;
        let mut unauthorized_excluded = 0usize;

        if let Some(root_obj) = hybrid.get_object(&root)? {
            if !self.scope.allows(&root_obj) {
                return Err(io::Error::new(
                    io::ErrorKind::PermissionDenied,
                    "root object is outside authorized collection scope",
                ));
            }
            visited.insert(root.as_str().to_owned());
            let prov = object_provenance(&root_obj);
            nodes.push(GraphNode {
                id: root_obj.id.as_str().to_owned(),
                kind: root_obj.kind.as_str().to_owned(),
                label: object_label(&root_obj),
                depth: 0,
                sources: vec![prov.source],
            });
            queue.push_back((root.clone(), 0));
        }

        while let Some((cur_id, depth)) = queue.pop_front() {
            if depth >= depth_cap {
                continue;
            }
            let rels = hybrid.relations_involving(&cur_id)?;
            for rel in rels {
                let (direction, peer_id) = if rel.from == cur_id {
                    ("out", rel.to.clone())
                } else {
                    ("in", rel.from.clone())
                };
                if let Some(peer_obj) = hybrid.get_object(&peer_id)? {
                    if !self.scope.allows(&peer_obj) {
                        unauthorized_excluded += 1;
                        continue;
                    }
                    if !visited.contains(peer_id.as_str()) {
                        if nodes.len() >= 128 {
                            truncated = true;
                            continue;
                        }
                        visited.insert(peer_id.as_str().to_owned());
                        let prov = object_provenance(&peer_obj);
                        nodes.push(GraphNode {
                            id: peer_obj.id.as_str().to_owned(),
                            kind: peer_obj.kind.as_str().to_owned(),
                            label: object_label(&peer_obj),
                            depth: depth + 1,
                            sources: vec![prov.source],
                        });
                        queue.push_back((peer_id.clone(), depth + 1));
                    }
                } else if !visited.contains(peer_id.as_str()) {
                    if nodes.len() >= 128 {
                        truncated = true;
                        continue;
                    }
                    visited.insert(peer_id.as_str().to_owned());
                    nodes.push(GraphNode {
                        id: peer_id.as_str().to_owned(),
                        kind: "unresolved".to_owned(),
                        label: peer_id.as_str().to_owned(),
                        depth: depth + 1,
                        sources: Vec::new(),
                    });
                }

                let key = (
                    rel.from.as_str().to_owned(),
                    rel.kind.as_str().to_owned(),
                    rel.to.as_str().to_owned(),
                );
                if edge_keys.insert(key) {
                    if edges.len() >= 256 {
                        truncated = true;
                    } else {
                        edges.push(RelationEdge {
                            from: rel.from.as_str().to_owned(),
                            kind: rel.kind.as_str().to_owned(),
                            to: rel.to.as_str().to_owned(),
                            direction: direction.to_owned(),
                        });
                    }
                }
            }
        }

        Ok(RelationGraph {
            root_id: root_id.to_owned(),
            max_depth: depth_cap,
            nodes,
            edges,
            truncated,
            unauthorized_excluded,
            elapsed_us: start.elapsed().as_micros().min(u64::MAX as u128) as u64,
        })
    }
}

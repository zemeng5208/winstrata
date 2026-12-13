//! 计划 040：跨来源共享索引、统一对象画像、检索与关系图。
//!
//! 所有检索、画像与关系图均受 `Core::open_hybrid` 保险库门禁与 `CollectionScope` 授权范围约束，
//! 显式暴露来源、置信度、证据与缺失来源状态（`REQ-18.01`、`REQ-26.02`）。

use std::collections::{BTreeMap, BTreeSet, VecDeque};
use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::time::Instant;

use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};
use winstrata_protocols::{Attribution, Completeness, Event, Id, Record};

use crate::{CollectionScope, Core, ObjectRecord, drive_path};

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

fn object_allowed(obj: &ObjectRecord, scope: &CollectionScope, canon_roots: &[PathBuf]) -> bool {
    if canon_roots.is_empty() && scope.roots.is_empty() {
        return true;
    }
    let Some(path_str) = obj.body.get("path").and_then(Value::as_str) else {
        return true;
    };
    let path = Path::new(path_str);
    if scope.admits_file(path) {
        return true;
    }
    if let Ok(canon) = fs::canonicalize(path) {
        let cleaned = drive_path(&canon);
        return canon_roots
            .iter()
            .any(|root| crate::scope::under_root(&cleaned, root));
    }
    false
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
        .unwrap_or("observed")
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

fn active_scope_and_roots(core: &mut Core) -> (CollectionScope, Vec<PathBuf>) {
    let scope = core
        .onboarding()
        .ok()
        .map(|o| o.scope)
        .unwrap_or_default();
    let canon_roots: Vec<PathBuf> = scope
        .roots
        .iter()
        .filter_map(|r| fs::canonicalize(r).ok().map(|c| drive_path(&c)))
        .collect();
    (scope, canon_roots)
}

impl Core {
    /// 跨已授权来源检索对象与关联事件，强制核验保险库解锁与采集范围，并汇报耗时与缺失来源。
    pub fn search_index(&mut self, query: &SearchQuery) -> io::Result<SearchResult> {
        let start = Instant::now();
        let hybrid = self.open_hybrid()?;
        let (scope, canon_roots) = active_scope_and_roots(self);

        let needle = query.text.trim().to_ascii_lowercase();
        let limit = if query.limit == 0 {
            32
        } else {
            query.limit.min(100)
        };
        let objects = hybrid.list_objects(4096)?;
        let total_scanned = objects.len();

        let min_ns = query.min_unix_ns.unwrap_or(i64::MIN);
        let max_ns = query.max_unix_ns.unwrap_or(i64::MAX);
        let all_events = hybrid.all_events_in_time(min_ns, max_ns, 4096)?;

        let mut events_by_subject: BTreeMap<String, Vec<ProfileEvent>> = BTreeMap::new();
        let mut observed_sources: BTreeSet<String> = BTreeSet::new();
        for ev in &all_events {
            observed_sources.insert(ev.source.provider.as_str().to_owned());
            if let Some((subj_id, pe)) = extract_event_meta(ev) {
                events_by_subject.entry(subj_id).or_default().push(pe);
            }
        }

        let mut hits = Vec::new();
        let mut scope_filtered = 0usize;
        let mut unauthorized_excluded = 0usize;

        for obj in &objects {
            if !object_allowed(obj, &scope, &canon_roots) {
                unauthorized_excluded += 1;
                continue;
            }
            let prov = object_provenance(obj);
            observed_sources.insert(prov.source.clone());

            if !query.kinds.is_empty()
                && !query.kinds.iter().any(|k| k.eq_ignore_ascii_case(obj.kind.as_str()))
            {
                scope_filtered += 1;
                continue;
            }

            let mut obj_sources: BTreeSet<String> = BTreeSet::new();
            obj_sources.insert(prov.source.clone());
            let ev_list = events_by_subject
                .get(obj.id.as_str())
                .map(Vec::as_slice)
                .unwrap_or(&[]);
            for pe in ev_list {
                obj_sources.insert(pe.source.clone());
            }
            if !query.sources.is_empty()
                && !query
                    .sources
                    .iter()
                    .any(|s| obj_sources.iter().any(|os| os.eq_ignore_ascii_case(s)))
            {
                scope_filtered += 1;
                continue;
            }

            let mut matched_fields = Vec::new();
            if needle.is_empty() {
                matched_fields.push("all".to_owned());
            } else {
                if obj.id.as_str().to_ascii_lowercase().contains(&needle) {
                    matched_fields.push("id".to_owned());
                }
                if obj.kind.as_str().to_ascii_lowercase().contains(&needle) {
                    matched_fields.push("kind".to_owned());
                }
                for (k, v) in &obj.body {
                    let text = match v {
                        Value::String(s) => s.to_ascii_lowercase(),
                        other => other.to_string().to_ascii_lowercase(),
                    };
                    if text.contains(&needle) {
                        matched_fields.push(k.clone());
                    }
                }
                if ev_list.iter().any(|pe| {
                    pe.event_type.to_ascii_lowercase().contains(&needle)
                        || pe.source.to_ascii_lowercase().contains(&needle)
                }) {
                    matched_fields.push("events".to_owned());
                }
            }
            if matched_fields.is_empty() {
                continue;
            }

            let rels = hybrid.relations_involving(&obj.id)?;
            hits.push(SearchHit {
                id: obj.id.as_str().to_owned(),
                kind: obj.kind.as_str().to_owned(),
                label: object_label(obj),
                matched_fields,
                sources: obj_sources.into_iter().collect(),
                provenance: prov,
                relation_count: rels.len(),
                event_count: ev_list.len(),
            });
            if hits.len() >= limit {
                break;
            }
        }

        let missing_sources = EXPECTED_SOURCES
            .iter()
            .filter(|s| !observed_sources.contains(**s))
            .map(|s| (*s).to_owned())
            .collect();

        Ok(SearchResult {
            query: query.text.clone(),
            hits,
            total_scanned,
            elapsed_us: start.elapsed().as_micros().min(u64::MAX as u128) as u64,
            scope_filtered,
            unauthorized_excluded,
            missing_sources,
        })
    }

    /// 构建单一对象的跨来源共享画像（含来源置信度、入/出边关系、近期事件及缺失来源清单）。
    pub fn object_profile(&mut self, id: &str) -> io::Result<Option<ObjectProfile>> {
        let start = Instant::now();
        let hybrid = self.open_hybrid()?;
        let (scope, canon_roots) = active_scope_and_roots(self);
        let obj_id = Id::new(id).map_err(|_| io::Error::new(io::ErrorKind::InvalidInput, "invalid object id"))?;
        let Some(obj) = hybrid.get_object(&obj_id)? else {
            return Ok(None);
        };
        if !object_allowed(&obj, &scope, &canon_roots) {
            return Err(io::Error::new(
                io::ErrorKind::PermissionDenied,
                "object is outside authorized collection scope",
            ));
        }

        let base_prov = object_provenance(&obj);
        let mut sources: BTreeSet<String> = BTreeSet::new();
        sources.insert(base_prov.source.clone());
        let mut provenance = vec![base_prov];

        let all_events = hybrid.all_events_in_time(i64::MIN, i64::MAX, 4096)?;
        let mut recent_events = Vec::new();
        for ev in &all_events {
            if let Some((subj_id, pe)) = extract_event_meta(ev)
                && subj_id == obj.id.as_str()
            {
                if sources.insert(pe.source.clone()) {
                    provenance.push(Provenance {
                        source: pe.source.clone(),
                        confidence: pe.attribution.clone(),
                        evidence: pe.evidence.clone(),
                    });
                }
                recent_events.push(pe);
            }
        }
        if recent_events.len() > 64 {
            let drop_n = recent_events.len() - 64;
            recent_events.drain(0..drop_n);
        }

        let raw_rels = hybrid.relations_involving(&obj.id)?;
        let mut relations = Vec::new();
        for r in raw_rels {
            let direction = if r.from == obj.id { "out" } else { "in" };
            let peer_id = if direction == "out" { &r.to } else { &r.from };
            if let Some(peer) = hybrid.get_object(peer_id)?
                && !object_allowed(&peer, &scope, &canon_roots)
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
            missing_sources,
            elapsed_us: start.elapsed().as_micros().min(u64::MAX as u128) as u64,
        }))
    }

    /// 从指定对象出发执行有界广度优先遍历，生成跨来源对象关系图（最大深度 3、最多 128 节点）。
    pub fn relation_graph(&mut self, root_id: &str, max_depth: usize) -> io::Result<RelationGraph> {
        let start = Instant::now();
        let hybrid = self.open_hybrid()?;
        let (scope, canon_roots) = active_scope_and_roots(self);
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
            if !object_allowed(&root_obj, &scope, &canon_roots) {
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
                    if !object_allowed(&peer_obj, &scope, &canon_roots) {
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

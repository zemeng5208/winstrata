//! 计划 042：受授权范围与加密明文确认约束的真实 JSON / CSV / HTML 报告导出。

use std::fmt::Write as _;
use std::fs;
use std::io::{self, ErrorKind};
use std::path::{Component, Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

use serde::{Deserialize, Serialize};
use serde_json::json;
use winstrata_protocols::{Attribution, Record};

use crate::{Core, SearchQuery, drive_path, scope, storage, vault};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ExportFormat {
    Json,
    Csv,
    Html,
}

impl ExportFormat {
    pub fn parse(raw: &str) -> io::Result<Self> {
        match raw.trim().to_ascii_lowercase().as_str() {
            "json" => Ok(Self::Json),
            "csv" => Ok(Self::Csv),
            "html" => Ok(Self::Html),
            _ => Err(io::Error::new(
                ErrorKind::InvalidInput,
                "export format must be json, csv, or html",
            )),
        }
    }

    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Json => "json",
            Self::Csv => "csv",
            Self::Html => "html",
        }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct ExportRequest {
    pub format: ExportFormat,
    pub dest_path: PathBuf,
    #[serde(default)]
    pub query: String,
    #[serde(default)]
    pub start_ns: Option<i64>,
    #[serde(default)]
    pub end_ns: Option<i64>,
    #[serde(default)]
    pub confirm_plaintext: bool,
    #[serde(default)]
    pub title: String,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct ExportReport {
    pub format: ExportFormat,
    pub dest_path: PathBuf,
    pub objects: usize,
    pub events: usize,
    pub bytes: usize,
    pub plaintext_converted: bool,
    pub sha256: String,
}

fn verify_export_path(path: &Path, allowed_roots: &[PathBuf]) -> io::Result<PathBuf> {
    if path.components().any(|c| matches!(c, Component::ParentDir)) {
        return Err(io::Error::new(
            ErrorKind::PermissionDenied,
            "export path traversal is not permitted",
        ));
    }
    storage::validate_path(path)
        .map_err(|_| io::Error::new(ErrorKind::PermissionDenied, "invalid export path"))?;
    let file_name = path
        .file_name()
        .and_then(|s| s.to_str())
        .filter(|s| !s.is_empty() && !s.chars().any(char::is_control))
        .ok_or_else(|| io::Error::new(ErrorKind::InvalidInput, "invalid export file name"))?;
    let parent = path
        .parent()
        .ok_or_else(|| io::Error::new(ErrorKind::PermissionDenied, "export parent required"))?;
    let pmeta = fs::symlink_metadata(parent)?;
    if pmeta.file_type().is_symlink() || !pmeta.is_dir() {
        return Err(io::Error::new(
            ErrorKind::PermissionDenied,
            "export parent must be a regular directory",
        ));
    }
    #[cfg(windows)]
    {
        use std::os::windows::fs::MetadataExt;
        use windows_sys::Win32::Storage::FileSystem::FILE_ATTRIBUTE_REPARSE_POINT;
        if pmeta.file_attributes() & FILE_ATTRIBUTE_REPARSE_POINT != 0 {
            return Err(io::Error::new(
                ErrorKind::PermissionDenied,
                "reparse-point export directory is not permitted",
            ));
        }
    }
    let canon_parent = drive_path(&fs::canonicalize(parent)?);
    if !allowed_roots
        .iter()
        .any(|root| scope::under_root(&canon_parent, root))
    {
        return Err(io::Error::new(
            ErrorKind::PermissionDenied,
            "export path is outside authorized collection scope",
        ));
    }
    Ok(canon_parent.join(file_name))
}

fn csv_escape(raw: &str) -> String {
    let clean = raw.replace(['\r', '\n'], " ");
    if clean.contains([',', '"']) {
        format!("\"{}\"", clean.replace('"', "\"\""))
    } else {
        clean
    }
}

fn html_escape(raw: &str) -> String {
    let mut out = String::with_capacity(raw.len());
    for ch in raw.chars() {
        match ch {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            '\'' => out.push_str("&#39;"),
            _ => out.push(ch),
        }
    }
    out
}

impl Core {
    /// 生成受范围与加密明文确认门禁约束的真实 JSON / CSV / HTML 报告。
    pub fn export_report(&mut self, req: &ExportRequest) -> io::Result<ExportReport> {
        let (dir, _) = self.active(1)?;
        let encrypted = vault::exists(&dir)?;
        if encrypted && !req.confirm_plaintext {
            return Err(io::Error::new(
                ErrorKind::PermissionDenied,
                "plaintext export of encrypted workspace requires explicit confirmation",
            ));
        }
        let hybrid = self.open_hybrid()?;
        let onboarding = self.onboarding()?;
        let allowed_roots: Vec<PathBuf> = onboarding
            .scope
            .roots
            .iter()
            .filter_map(|r| fs::canonicalize(r).ok().map(|c| drive_path(&c)))
            .collect();
        let dest = verify_export_path(&req.dest_path, &allowed_roots)?;

        let min_ns = req.start_ns.unwrap_or(i64::MIN);
        let max_ns = req.end_ns.unwrap_or(i64::MAX);
        let events = hybrid.all_events_in_time(min_ns, max_ns, 2048)?;
        drop(hybrid);

        let search = self.search_index(&SearchQuery {
            text: req.query.clone(),
            min_unix_ns: req.start_ns,
            max_unix_ns: req.end_ns,
            limit: 100,
            ..Default::default()
        })?;

        let title = if req.title.trim().is_empty() {
            "WinStrata Analysis Export".to_owned()
        } else {
            req.title
                .chars()
                .filter(|c| !c.is_control())
                .take(96)
                .collect()
        };
        let now_ns = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_nanos().min(i64::MAX as u128) as i64)
            .unwrap_or(0);

        let event_rows: Vec<(String, String, i64, String, String)> = events
            .iter()
            .map(|ev| {
                let provider = ev.source.provider.as_str().to_owned();
                let ts = ev.time.unix_ns.get();
                match &ev.record {
                    Record::Observation {
                        event_type,
                        attribution,
                        ..
                    } => {
                        let (conf, evi) = match attribution {
                            Attribution::Observed { evidence } => {
                                ("observed", evidence.as_str().to_owned())
                            }
                            Attribution::Inferred { evidence } => {
                                ("inferred", evidence.as_str().to_owned())
                            }
                            Attribution::Unknown => ("unknown", "unknown".to_owned()),
                        };
                        (
                            provider,
                            event_type.as_str().to_owned(),
                            ts,
                            conf.to_owned(),
                            evi,
                        )
                    }
                    Record::Gap { reason, .. } => (
                        provider,
                        format!("gap.{reason:?}"),
                        ts,
                        "observed".to_owned(),
                        "gap".to_owned(),
                    ),
                }
            })
            .collect();

        let bytes = match req.format {
            ExportFormat::Json => {
                let ev_json: Vec<_> = event_rows
                    .iter()
                    .map(|(src, typ, ts, conf, evi)| {
                        json!({
                            "source": src,
                            "event_type": typ,
                            "unix_ns": ts,
                            "confidence": conf,
                            "evidence": evi
                        })
                    })
                    .collect();
                serde_json::to_vec_pretty(&json!({
                    "format_version": 1,
                    "title": title,
                    "generated_unix_ns": now_ns,
                    "plaintext_converted": encrypted,
                    "objects": search.hits,
                    "events": ev_json,
                    "missing_sources": search.missing_sources
                }))
                .map_err(|e| io::Error::other(e.to_string()))?
            }
            ExportFormat::Csv => {
                let mut buf = String::from(
                    "record_type,id,kind,source,event_type,unix_ns,confidence,evidence\n",
                );
                for hit in &search.hits {
                    let _ = writeln!(
                        buf,
                        "object,{},{},{},,,{},{}",
                        csv_escape(&hit.id),
                        csv_escape(&hit.kind),
                        csv_escape(&hit.provenance.source),
                        csv_escape(&hit.provenance.confidence),
                        csv_escape(&hit.provenance.evidence),
                    );
                }
                for (src, typ, ts, conf, evi) in &event_rows {
                    let _ = writeln!(
                        buf,
                        "event,,,{},{},{},{},{}",
                        csv_escape(src),
                        csv_escape(typ),
                        ts,
                        csv_escape(conf),
                        csv_escape(evi),
                    );
                }
                buf.into_bytes()
            }
            ExportFormat::Html => {
                let mut html = String::new();
                let _ = write!(
                    html,
                    "<!DOCTYPE html><html lang=\"en\"><head><meta charset=\"utf-8\"><title>{}</title></head><body><h1>{}</h1><p>Objects: {} | Events: {}</p><table><thead><tr><th>Type</th><th>ID / Event</th><th>Source</th><th>Confidence</th><th>Evidence</th></tr></thead><tbody>",
                    html_escape(&title),
                    html_escape(&title),
                    search.hits.len(),
                    event_rows.len()
                );
                for hit in &search.hits {
                    let _ = write!(
                        html,
                        "<tr><td>object</td><td>{}</td><td>{}</td><td>{}</td><td>{}</td></tr>",
                        html_escape(&hit.id),
                        html_escape(&hit.provenance.source),
                        html_escape(&hit.provenance.confidence),
                        html_escape(&hit.provenance.evidence),
                    );
                }
                for (src, typ, _ts, conf, evi) in &event_rows {
                    let _ = write!(
                        html,
                        "<tr><td>event</td><td>{}</td><td>{}</td><td>{}</td><td>{}</td></tr>",
                        html_escape(typ),
                        html_escape(src),
                        html_escape(conf),
                        html_escape(evi),
                    );
                }
                let _ = write!(
                    html,
                    "</tbody></table><footer>Missing sources: {}</footer></body></html>",
                    html_escape(&search.missing_sources.join(", "))
                );
                html.into_bytes()
            }
        };

        let digest = crate::sha256_reader(bytes.as_slice())?;
        let mut sha256 = String::with_capacity(64);
        for b in digest {
            let _ = write!(&mut sha256, "{b:02x}");
        }

        let tmp = dest.with_extension("wexp.tmp");
        fs::write(&tmp, &bytes)?;
        if dest.exists() {
            let _ = fs::remove_file(&dest);
        }
        fs::rename(&tmp, &dest)?;

        Ok(ExportReport {
            format: req.format,
            dest_path: dest,
            objects: search.hits.len(),
            events: event_rows.len(),
            bytes: bytes.len(),
            plaintext_converted: encrypted,
            sha256,
        })
    }
}

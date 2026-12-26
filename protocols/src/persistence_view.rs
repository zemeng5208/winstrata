//! 内置服务、启动项持久化只读共享协议。宿主核验权限与范围，消息本身不授予权限。

use std::collections::BTreeSet;

use serde::{Deserialize, Serialize};

pub const MAX_TRANSFER: usize = crate::process_modules::MAX_TRANSFER;
pub const MAX_FACTS: usize = 2048;
pub const MAX_UNREADABLE_SCOPES: usize = 16;
pub const PAGE_LIMIT: usize = 24;

pub const PERSISTENCE_FLAGS: [&str; 9] = [
    "auto_start",
    "non_system_path",
    "unquoted_spaces",
    "config_unavailable",
    "exit_nonzero",
    "binary_absent",
    "disabled",
    "partial_read",
    "machine_scope",
];

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ServiceFact {
    pub kind: String,
    pub name: String,
    pub state: String,
    pub start_type: String,
    pub binary: Option<String>,
    pub pid: Option<u32>,
    pub win32_exit: u32,
    pub service_exit: u32,
    pub config_error: Option<i32>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ServiceSample {
    pub sequence: String,
    pub sampled_ns: String,
    pub evidence: String,
    pub coverage: String,
    pub truncated: bool,
    pub permission_denied: bool,
    pub services_unreadable: bool,
    pub driver_permission_denied: bool,
    pub source_failure: Option<String>,
    pub total_services: usize,
    pub total_drivers: usize,
    pub facts: Vec<ServiceFact>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct StartupFact {
    pub id: String,
    pub kind: String,
    pub origin: String,
    pub scope: String,
    pub location: String,
    pub command: String,
    pub schedule: String,
    pub enabled: bool,
    pub principal: String,
    pub partial: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct StartupSample {
    pub sequence: String,
    pub sampled_ns: String,
    pub evidence: String,
    pub coverage: String,
    pub truncated: bool,
    pub unreadable_scopes: Vec<String>,
    pub source_failure: Option<String>,
    pub total_startup: usize,
    pub total_tasks: usize,
    pub facts: Vec<StartupFact>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct PersistenceRow {
    pub kind: String,
    pub id: String,
    pub name: String,
    pub state: String,
    pub detail: String,
    pub path: Option<String>,
    pub origin: Option<String>,
    pub scope: Option<String>,
    pub principal: Option<String>,
    pub flags: Vec<String>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct PersistenceCounts {
    pub services: usize,
    pub drivers: usize,
    pub startup: usize,
    pub tasks: usize,
    pub flagged: usize,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct PersistencePageRequest {
    pub sample: String,
    pub kind: String,
    pub flagged_only: bool,
    pub offset: usize,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct PersistencePluginPage {
    pub sample: String,
    pub services_sequence: Option<String>,
    pub services_sampled_ns: Option<String>,
    pub services_coverage: Option<String>,
    pub startup_sequence: Option<String>,
    pub startup_sampled_ns: Option<String>,
    pub startup_coverage: Option<String>,
    pub checked_ns: String,
    pub partial: bool,
    pub counts: PersistenceCounts,
    pub kind: String,
    pub flagged_only: bool,
    pub total: usize,
    pub matched: usize,
    pub offset: usize,
    pub next_offset: Option<usize>,
    pub rows: Vec<PersistenceRow>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct PersistencePage {
    pub sample: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub reader: Option<u8>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub requests: Option<usize>,
    pub services_pid: Option<u32>,
    pub startup_pid: Option<u32>,
    pub security_pid: u32,
    pub services_sequence: Option<String>,
    pub services_sampled_ns: Option<String>,
    pub services_coverage: Option<String>,
    pub startup_sequence: Option<String>,
    pub startup_sampled_ns: Option<String>,
    pub startup_coverage: Option<String>,
    pub checked_ns: String,
    pub partial: bool,
    pub counts: PersistenceCounts,
    pub kind: String,
    pub flagged_only: bool,
    pub total: usize,
    pub matched: usize,
    pub offset: usize,
    pub next_offset: Option<usize>,
    pub rows: Vec<PersistenceRow>,
}

pub fn positive_u64(text: &str) -> bool {
    text.parse::<u64>()
        .is_ok_and(|value| value > 0 && value.to_string() == text)
}

pub fn positive_i64(text: &str) -> bool {
    text.parse::<i64>()
        .is_ok_and(|value| value > 0 && value.to_string() == text)
}

pub fn valid_kind_filter(kind: &str) -> bool {
    matches!(kind, "all" | "service" | "driver" | "startup" | "task")
}

pub fn valid_flag(flag: &str) -> bool {
    PERSISTENCE_FLAGS.contains(&flag)
}

fn clean_required(text: &str, max: usize) -> bool {
    !text.is_empty() && text.len() <= max && !text.chars().any(char::is_control)
}

fn clean_optional(text: &str, max: usize) -> bool {
    text.len() <= max && !text.chars().any(char::is_control)
}

impl ServiceFact {
    pub fn valid(&self) -> bool {
        matches!(self.kind.as_str(), "service" | "driver")
            && clean_required(&self.name, 240)
            && matches!(
                self.state.as_str(),
                "stopped"
                    | "start-pending"
                    | "stop-pending"
                    | "running"
                    | "continue-pending"
                    | "pause-pending"
                    | "paused"
                    | "unknown"
            )
            && matches!(
                self.start_type.as_str(),
                "boot" | "system" | "auto" | "demand" | "disabled" | "unknown"
            )
            && self
                .binary
                .as_deref()
                .is_none_or(|path| clean_required(path, 1024))
            && self.pid != Some(0)
    }
}

impl ServiceSample {
    pub fn valid(&self) -> bool {
        if !positive_u64(&self.sequence)
            || !positive_i64(&self.sampled_ns)
            || !matches!(self.evidence.as_str(), "scm" | "procfs")
            || !matches!(self.coverage.as_str(), "complete" | "active_only")
            || !self
                .source_failure
                .as_deref()
                .is_none_or(|reason| clean_required(reason, 240))
            || self.facts.len() > MAX_FACTS
        {
            return false;
        }
        let mut services = 0usize;
        let mut drivers = 0usize;
        for fact in &self.facts {
            if !fact.valid() {
                return false;
            }
            if fact.kind == "service" {
                services += 1;
            } else {
                drivers += 1;
            }
        }
        if services > self.total_services || drivers > self.total_drivers {
            return false;
        }
        if !self.truncated && (services != self.total_services || drivers != self.total_drivers) {
            return false;
        }
        true
    }
}

impl StartupFact {
    pub fn valid(&self) -> bool {
        clean_required(&self.id, 256)
            && matches!(self.kind.as_str(), "startup" | "task")
            && matches!(
                self.origin.as_str(),
                "folder"
                    | "run"
                    | "run-once"
                    | "policy-run"
                    | "autostart"
                    | "cron"
                    | "timer"
                    | "scheduled-task"
            )
            && clean_required(&self.scope, 64)
            && clean_optional(&self.location, 512)
            && clean_optional(&self.command, 512)
            && clean_optional(&self.schedule, 128)
            && clean_optional(&self.principal, 128)
            && self
                .partial
                .as_deref()
                .is_none_or(|reason| clean_required(reason, 64))
    }
}

impl StartupSample {
    pub fn valid(&self) -> bool {
        if !positive_u64(&self.sequence)
            || !positive_i64(&self.sampled_ns)
            || !matches!(self.evidence.as_str(), "windows" | "host-files")
            || !matches!(self.coverage.as_str(), "windows" | "host_files")
            || self.unreadable_scopes.len() > MAX_UNREADABLE_SCOPES
            || !self
                .unreadable_scopes
                .iter()
                .all(|scope| clean_required(scope, 64))
            || !self
                .source_failure
                .as_deref()
                .is_none_or(|reason| clean_required(reason, 240))
            || self.facts.len() > MAX_FACTS
        {
            return false;
        }
        let mut startup = 0usize;
        let mut tasks = 0usize;
        for fact in &self.facts {
            if !fact.valid() {
                return false;
            }
            if fact.kind == "startup" {
                startup += 1;
            } else {
                tasks += 1;
            }
        }
        if startup > self.total_startup || tasks > self.total_tasks {
            return false;
        }
        if !self.truncated && (startup != self.total_startup || tasks != self.total_tasks) {
            return false;
        }
        true
    }
}

impl PersistenceRow {
    pub fn valid(&self) -> bool {
        if !matches!(self.kind.as_str(), "service" | "driver" | "startup" | "task")
            || !clean_required(&self.id, 256)
            || !clean_required(&self.name, 240)
            || !clean_required(&self.state, 32)
            || !clean_optional(&self.detail, 512)
            || !self
                .path
                .as_deref()
                .is_none_or(|path| clean_required(path, 1024))
            || !self
                .origin
                .as_deref()
                .is_none_or(|origin| clean_required(origin, 32))
            || !self
                .scope
                .as_deref()
                .is_none_or(|scope| clean_required(scope, 64))
            || !self
                .principal
                .as_deref()
                .is_none_or(|principal| clean_required(principal, 128))
            || self.flags.len() > PERSISTENCE_FLAGS.len()
        {
            return false;
        }
        let mut seen = BTreeSet::new();
        self.flags
            .iter()
            .all(|flag| valid_flag(flag) && seen.insert(flag.as_str()))
    }
}

fn valid_page_body(
    sample: &str,
    has_services: bool,
    has_startup: bool,
    services_sequence: Option<&str>,
    services_sampled_ns: Option<&str>,
    services_coverage: Option<&str>,
    startup_sequence: Option<&str>,
    startup_sampled_ns: Option<&str>,
    startup_coverage: Option<&str>,
    checked_ns: &str,
    counts: &PersistenceCounts,
    kind: &str,
    flagged_only: bool,
    total: usize,
    matched: usize,
    offset: usize,
    next_offset: Option<usize>,
    rows: &[PersistenceRow],
) -> bool {
    if !clean_required(sample, 80)
        || (!has_services && !has_startup)
        || !positive_i64(checked_ns)
        || !valid_kind_filter(kind)
        || rows.len() > PAGE_LIMIT
    {
        return false;
    }
    if has_services {
        if !services_sequence.is_some_and(positive_u64)
            || !services_sampled_ns.is_some_and(positive_i64)
            || !matches!(services_coverage, Some("complete" | "active_only" | "partial"))
        {
            return false;
        }
    } else if services_sequence.is_some()
        || services_sampled_ns.is_some()
        || services_coverage.is_some()
    {
        return false;
    }
    if has_startup {
        if !startup_sequence.is_some_and(positive_u64)
            || !startup_sampled_ns.is_some_and(positive_i64)
            || !matches!(startup_coverage, Some("windows" | "host_files" | "partial"))
        {
            return false;
        }
    } else if startup_sequence.is_some()
        || startup_sampled_ns.is_some()
        || startup_coverage.is_some()
    {
        return false;
    }
    let sum = counts
        .services
        .saturating_add(counts.drivers)
        .saturating_add(counts.startup)
        .saturating_add(counts.tasks);
    if sum != total || counts.flagged > total || matched > total {
        return false;
    }
    if matched == 0 {
        if offset != 0 || !rows.is_empty() || next_offset.is_some() {
            return false;
        }
    } else {
        if offset >= matched {
            return false;
        }
        let expected_len = (matched - offset).min(PAGE_LIMIT);
        let expected_next = (offset + expected_len < matched).then_some(offset + expected_len);
        if rows.len() != expected_len || next_offset != expected_next {
            return false;
        }
    }
    rows.iter().all(|row| {
        row.valid()
            && (kind == "all" || row.kind == kind)
            && (!flagged_only || !row.flags.is_empty())
    })
}

impl PersistencePluginPage {
    pub fn valid(&self, has_services: bool, has_startup: bool) -> bool {
        valid_page_body(
            &self.sample,
            has_services,
            has_startup,
            self.services_sequence.as_deref(),
            self.services_sampled_ns.as_deref(),
            self.services_coverage.as_deref(),
            self.startup_sequence.as_deref(),
            self.startup_sampled_ns.as_deref(),
            self.startup_coverage.as_deref(),
            &self.checked_ns,
            &self.counts,
            &self.kind,
            self.flagged_only,
            self.total,
            self.matched,
            self.offset,
            self.next_offset,
            &self.rows,
        )
    }

    pub fn into_page(
        self,
        services_pid: Option<u32>,
        startup_pid: Option<u32>,
        security_pid: u32,
        reader: Option<u8>,
        requests: Option<usize>,
    ) -> PersistencePage {
        PersistencePage {
            sample: self.sample,
            reader,
            requests,
            services_pid,
            startup_pid,
            security_pid,
            services_sequence: self.services_sequence,
            services_sampled_ns: self.services_sampled_ns,
            services_coverage: self.services_coverage,
            startup_sequence: self.startup_sequence,
            startup_sampled_ns: self.startup_sampled_ns,
            startup_coverage: self.startup_coverage,
            checked_ns: self.checked_ns,
            partial: self.partial,
            counts: self.counts,
            kind: self.kind,
            flagged_only: self.flagged_only,
            total: self.total,
            matched: self.matched,
            offset: self.offset,
            next_offset: self.next_offset,
            rows: self.rows,
        }
    }
}

impl PersistencePage {
    pub fn valid(&self) -> bool {
        if self.security_pid == 0
            || self.services_pid == Some(0)
            || self.startup_pid == Some(0)
            || self.services_pid == Some(self.security_pid)
            || self.startup_pid == Some(self.security_pid)
            || self
                .services_pid
                .is_some_and(|svc| self.startup_pid == Some(svc))
        {
            return false;
        }
        let reader_ok = match (self.reader, self.requests) {
            (None, None) => true,
            (Some(reader), Some(requests)) => {
                (2..=16).contains(&requests)
                    && (1..=16).contains(&reader)
                    && usize::from(reader) <= requests
            }
            _ => false,
        };
        reader_ok
            && valid_page_body(
                &self.sample,
                self.services_pid.is_some(),
                self.startup_pid.is_some(),
                self.services_sequence.as_deref(),
                self.services_sampled_ns.as_deref(),
                self.services_coverage.as_deref(),
                self.startup_sequence.as_deref(),
                self.startup_sampled_ns.as_deref(),
                self.startup_coverage.as_deref(),
                &self.checked_ns,
                &self.counts,
                &self.kind,
                self.flagged_only,
                self.total,
                self.matched,
                self.offset,
                self.next_offset,
                &self.rows,
            )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_service() -> ServiceSample {
        ServiceSample {
            sequence: "5".into(),
            sampled_ns: "1700000000000000001".into(),
            evidence: "scm".into(),
            coverage: "complete".into(),
            truncated: false,
            permission_denied: false,
            services_unreadable: false,
            driver_permission_denied: false,
            source_failure: None,
            total_services: 1,
            total_drivers: 0,
            facts: vec![ServiceFact {
                kind: "service".into(),
                name: "Spooler".into(),
                state: "running".into(),
                start_type: "auto".into(),
                binary: Some(r"C:\Windows\System32\spoolsv.exe".into()),
                pid: Some(420),
                win32_exit: 0,
                service_exit: 0,
                config_error: None,
            }],
        }
    }

    fn sample_startup() -> StartupSample {
        StartupSample {
            sequence: "3".into(),
            sampled_ns: "1700000000000000002".into(),
            evidence: "windows".into(),
            coverage: "windows".into(),
            truncated: false,
            unreadable_scopes: Vec::new(),
            source_failure: None,
            total_startup: 1,
            total_tasks: 0,
            facts: vec![StartupFact {
                id: "hkcu-run:Updater".into(),
                kind: "startup".into(),
                origin: "run".into(),
                scope: "hkcu-run".into(),
                location: r"HKCU\Software\Microsoft\Windows\CurrentVersion\Run".into(),
                command: r"C:\Users\demo\app.exe".into(),
                schedule: String::new(),
                enabled: true,
                principal: "hkcu".into(),
                partial: None,
            }],
        }
    }

    fn sample_page() -> PersistencePage {
        PersistencePage {
            sample: "per-100-1".into(),
            reader: None,
            requests: None,
            services_pid: Some(11),
            startup_pid: Some(12),
            security_pid: 13,
            services_sequence: Some("5".into()),
            services_sampled_ns: Some("1700000000000000001".into()),
            services_coverage: Some("complete".into()),
            startup_sequence: Some("3".into()),
            startup_sampled_ns: Some("1700000000000000002".into()),
            startup_coverage: Some("windows".into()),
            checked_ns: "1700000000000000009".into(),
            partial: false,
            counts: PersistenceCounts {
                services: 1,
                drivers: 0,
                startup: 0,
                tasks: 0,
                flagged: 1,
            },
            kind: "all".into(),
            flagged_only: false,
            total: 1,
            matched: 1,
            offset: 0,
            next_offset: None,
            rows: vec![PersistenceRow {
                kind: "service".into(),
                id: "service:Spooler".into(),
                name: "Spooler".into(),
                state: "running".into(),
                detail: "start=auto;win32=0;svc=0".into(),
                path: Some(r"C:\Windows\System32\spoolsv.exe".into()),
                origin: Some("scm".into()),
                scope: None,
                principal: None,
                flags: vec!["auto_start".into()],
            }],
        }
    }

    #[test]
    fn persistence_samples_roundtrip_and_reject_unknown_or_bad_scalars() {
        let svc = sample_service();
        assert!(svc.valid());
        let json = serde_json::to_string(&svc).unwrap();
        assert_eq!(serde_json::from_str::<ServiceSample>(&json).unwrap(), svc);
        let extra = format!("{},\"extra\":1}}", &json[..json.len() - 1]);
        assert!(serde_json::from_str::<ServiceSample>(&extra).is_err());

        let mut bad_svc = svc.clone();
        bad_svc.sequence = "01".into();
        assert!(!bad_svc.valid());
        let mut bad_svc = svc.clone();
        bad_svc.sampled_ns = "0".into();
        assert!(!bad_svc.valid());
        let mut bad_svc = svc.clone();
        bad_svc.facts[0].pid = Some(0);
        assert!(!bad_svc.valid());

        let st = sample_startup();
        assert!(st.valid());
        let json = serde_json::to_string(&st).unwrap();
        assert_eq!(serde_json::from_str::<StartupSample>(&json).unwrap(), st);
        let extra = format!("{},\"extra\":true}}", &json[..json.len() - 1]);
        assert!(serde_json::from_str::<StartupSample>(&extra).is_err());
    }

    #[test]
    fn persistence_page_enforces_flags_reader_bounds_and_provider_symmetry() {
        let page = sample_page();
        assert!(page.valid());
        let encoded = serde_json::to_string(&page).unwrap();
        assert!(!encoded.contains("\"reader\""));
        assert!(!encoded.contains("\"requests\""));
        assert_eq!(serde_json::from_str::<PersistencePage>(&encoded).unwrap(), page);

        let mut multi = page.clone();
        multi.reader = Some(2);
        multi.requests = Some(4);
        assert!(multi.valid());
        let multi_json = serde_json::to_string(&multi).unwrap();
        assert!(multi_json.contains("\"reader\":2"));
        assert!(multi_json.contains("\"requests\":4"));

        let mut bad_flag = page.clone();
        bad_flag.rows[0].flags.push("malware_suspicious".into());
        assert!(!bad_flag.valid());

        let mut dup_flag = page.clone();
        dup_flag.rows[0].flags.push("auto_start".into());
        assert!(!dup_flag.valid());

        let mut bad_reader = page.clone();
        bad_reader.reader = Some(1);
        bad_reader.requests = Some(1);
        assert!(!bad_reader.valid());

        let mut bad_pair = page.clone();
        bad_pair.reader = Some(3);
        bad_pair.requests = Some(2);
        assert!(!bad_pair.valid());

        let mut bad_pid = page.clone();
        bad_pid.services_pid = Some(13);
        assert!(!bad_pid.valid());

        let mut bad_meta = page.clone();
        bad_meta.services_pid = None;
        assert!(!bad_meta.valid());
    }
}

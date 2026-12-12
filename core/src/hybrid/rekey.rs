//! 轮换先写同卷私有暂存区。原子发布清单前不改变当前数据，发布后只能向前恢复。
//! 清单仅存类别、分段号和新旧 SHA-256，不包含路径、明文或解密密钥。
use super::*;
use crate::crypto::sha256_reader;
use std::path::{Path, PathBuf};

pub(crate) const STAGE: &str = "rotation.wst";
const LOG: u8 = 6;
const VAULT: u8 = 7;
const MAGIC: &[u8; 4] = b"WSK1";
const ENTRY: usize = 1 + 4 + 32 + 32;
const MAX_FILES: usize = 100_000;

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
struct Item(u8, u32);

impl Item {
    fn path(self, user: &Anchor, dirs: &[Anchor; 6]) -> io::Result<PathBuf> {
        match self {
            Item(VAULT, 0) => Ok(user.io_path().join(vault::VAULT_NAME)),
            Item(LOG, 0) => Ok(dirs[INDEXES as usize].io_path().join(JOURNAL)),
            Item(category, id) if category <= INDEXES && id > 0 => {
                Ok(segment_path(&dirs[category as usize], id))
            }
            _ => Err(invalid("unknown key rotation item")),
        }
    }

    fn staged(self, stage: &Anchor) -> PathBuf {
        stage.io_path().join(format!("{}-{}.part", self.0, self.1))
    }
}

fn read(path: &Path) -> io::Result<Vec<u8>> {
    let mut bytes = Vec::new();
    open_existing(path, false)?.read_to_end(&mut bytes)?;
    Ok(bytes)
}

fn stage_file(
    stage: &Anchor,
    plan: &mut Vec<u8>,
    item: Item,
    old: &[u8; 32],
    bytes: &[u8],
) -> io::Result<()> {
    if plan.len() >= 4 + ENTRY * MAX_FILES {
        return Err(input("rotation has too many files"));
    }
    write_private(&item.staged(stage), bytes)?;
    plan.push(item.0);
    plan.extend_from_slice(&item.1.to_le_bytes());
    plan.extend_from_slice(old);
    plan.extend_from_slice(&sha256_reader(bytes)?);
    Ok(())
}

pub(super) fn prepare(
    store: &Hybrid,
    previous: &[u8; 32],
    next: &[u8; 32],
    wrapped: &[u8],
) -> io::Result<()> {
    let user = &store.user;
    let seal = store.seal.as_ref().ok_or_else(vault::locked_error)?;
    let owner = seal.user();
    let workspace = seal.workspace();
    let journal = Item(LOG, 0);
    let bytes = read(&journal.path(user, &store.dirs)?)?;
    if bytes.len() < HEADER_LEN || bytes.get(..4) != Some(JOURNAL_MAGIC) {
        return Err(invalid("unsupported journal for key rotation"));
    }
    let (frames, end) = read_frames(&bytes, HEADER_LEN);
    if end != bytes.len() {
        return Err(invalid("incomplete journal before key rotation"));
    }
    let mut commits = Vec::with_capacity(frames.len());
    let mut groups = BTreeMap::<Item, Vec<(usize, usize)>>::new();
    for (_, payload) in frames {
        let record = decode_commit(&payload)?;
        for (idx, r) in record.refs.iter().enumerate() {
            if r.category > INDEXES || r.segment == 0 {
                return Err(invalid("bad segment category"));
            }
            match store.index.water.get(&(r.category, r.segment)) {
                Some(0) => continue,
                Some(_) => groups
                    .entry(Item(r.category, r.segment))
                    .or_default()
                    .push((commits.len(), idx)),
                None => return Err(invalid("unknown committed segment")),
            }
        }
        commits.push(record);
    }
    let stage = user.child(STAGE.as_ref(), true, true)?;
    write_private(&stage.io_path().join("owner"), MAGIC)?;
    sync_dir(&stage)?;
    sync_dir(user)?;
    let mut plan = MAGIC.to_vec();
    // 每次只读一个分段，轮换期间的载荷内存不随整个历史库增长。
    for (item, refs) in groups {
        let mut data = read(&item.path(user, &store.dirs)?)?;
        let old = sha256_reader(data.as_slice())?;
        for (i, j) in refs {
            let r = &mut commits[i].refs[j];
            let start = usize::try_from(r.offset).map_err(|_| invalid("bad segment offset"))?;
            let end = start
                .checked_add(r.len as usize)
                .ok_or_else(|| invalid("segment offset overflow"))?;
            let stored = data
                .get(start..end)
                .ok_or_else(|| invalid("truncated encrypted record"))?;
            if crc32(stored) != r.crc {
                return Err(invalid("record checksum does not match"));
            }
            let mut plain = vault::unpack_with(
                previous, &owner, &workspace, r.category, r.segment, r.offset, stored,
            )?;
            let sealed = vault::pack_with(
                next, &owner, &workspace, r.category, r.segment, r.offset, &plain,
            );
            crypto_wipe(&mut plain);
            let sealed = sealed?;
            if sealed.len() != stored.len() {
                return Err(invalid("rotated record changed size"));
            }
            data[start..end].copy_from_slice(&sealed);
            r.crc = crc32(&sealed);
            if r.category != CAPTURES {
                let offset = start
                    .checked_sub(4)
                    .ok_or_else(|| invalid("missing frame prefix"))?;
                data[offset..start].copy_from_slice(&r.crc.to_le_bytes());
            }
        }
        stage_file(&stage, &mut plan, item, &old, &data)?;
    }
    let mut body = Vec::with_capacity(bytes.len());
    body.extend_from_slice(&bytes[..HEADER_LEN]);
    for record in commits {
        body.extend_from_slice(&commit_frame(&encode_commit(&record)?)?);
    }
    stage_file(
        &stage,
        &mut plan,
        journal,
        &sha256_reader(bytes.as_slice())?,
        &body,
    )?;
    let vault = Item(VAULT, 0);
    let old = sha256_reader(open_existing(&vault.path(user, &store.dirs)?, false)?)?;
    stage_file(&stage, &mut plan, vault, &old, wrapped)?;
    plan.extend_from_slice(&sha256_reader(plan.as_slice())?);
    let draft = stage.io_path().join("draft");
    write_private(&draft, &plan)?;
    sync_dir(&stage)?;
    Ok(())
}

pub(super) fn commit(user: &Anchor) -> io::Result<()> {
    let stage = user.child(STAGE.as_ref(), false, true)?;
    let draft = stage.io_path().join("draft");
    let committed = stage.io_path().join("commit");
    files::replace_file(&draft, &committed)?;
    sync_dir(&stage)
}

// 写锁持有期间，先核对全部文件再续传。任一摘要不符都保留现场并拒绝正常回放。
pub(super) fn resume(user: &Anchor) -> io::Result<()> {
    let path = user.io_path().join(STAGE);
    match fs::symlink_metadata(&path) {
        Err(e) if e.kind() == ErrorKind::NotFound => return Ok(()),
        Err(e) => return Err(e),
        Ok(meta) if !meta.is_dir() => return Err(invalid("invalid key rotation directory")),
        _ => (),
    }
    let stage = user.child(STAGE.as_ref(), false, true)?;
    let committed = stage.io_path().join("commit");
    match open_existing(&committed, false) {
        Ok(file) => {
            let mut buf = Vec::new();
            file.take((4 + MAX_FILES * ENTRY + 33) as u64)
                .read_to_end(&mut buf)?;
            if buf.len() < 4 + ENTRY * 2 + 32
                || buf.len() > 4 + MAX_FILES * ENTRY + 32
                || !buf.starts_with(MAGIC)
                || !(buf.len() - 36).is_multiple_of(ENTRY)
            {
                return Err(invalid("invalid rotation manifest"));
            }
            let (plan, hash) = buf.split_at(buf.len() - 32);
            if sha256_reader(plan)? != hash {
                return Err(invalid("damaged rotation manifest"));
            }
            let dirs = data_dirs(user, false)?;
            let mut previous = None;
            let mut moves = Vec::new();
            let rows = plan[4..].as_chunks::<ENTRY>().0.iter();
            let count = rows.len();
            for (n, row) in rows.enumerate() {
                let item = Item(
                    row[0],
                    u32::from_le_bytes(row[1..5].try_into().expect("fixed width")),
                );
                if previous.is_some_and(|last| last >= item)
                    || (n == count - 2 && item != Item(LOG, 0))
                    || (n == count - 1 && item != Item(VAULT, 0))
                {
                    return Err(invalid("unordered rotation manifest"));
                }
                previous = Some(item);
                let source = item.staged(&stage);
                let target = item.path(user, &dirs)?;
                let current = sha256_reader(open_existing(&target, false)?)?;
                match open_existing(&source, false) {
                    Ok(file) if current == row[5..37] && sha256_reader(&file)? == row[37..] => {
                        moves.push(item)
                    }
                    Err(e) if e.kind() == ErrorKind::NotFound && current == row[37..] => (),
                    _ => return Err(invalid("rotation image does not match its manifest")),
                }
            }
            for item in moves {
                let source = item.staged(&stage);
                files::replace_file(&source, &item.path(user, &dirs)?)?;
            }
            for dir in &dirs {
                sync_dir(dir)?;
            }
            sync_dir(user)?;
            fs::remove_file(committed)?;
            sync_dir(&stage)?;
        }
        Err(e) if e.kind() == ErrorKind::NotFound => (),
        Err(e) => return Err(e),
    }
    discard_preparation(&stage)?;
    drop(stage);
    fs::remove_dir(&path)?;
    sync_dir(user)
}

fn discard_preparation(stage: &Anchor) -> io::Result<()> {
    let owner = stage.io_path().join("owner");
    let mut parts = Vec::new();
    for entry in fs::read_dir(stage.io_path())? {
        let entry = entry?;
        let name = entry.file_name();
        if name == "owner" {
            continue;
        }
        let valid = name
            .to_str()
            .and_then(|s| s.strip_suffix(".part"))
            .and_then(|s| s.split_once('-'))
            .and_then(|(c, i)| Some(Item(c.parse().ok()?, i.parse().ok()?)))
            .is_some_and(|item| item.0 <= VAULT && item.staged(stage) == entry.path());
        if !valid && name != "draft" {
            return Err(invalid("unexpected rotation artifact"));
        }
        open_existing(&entry.path(), false)?;
        if parts.len() > MAX_FILES {
            return Err(invalid("too many staged files"));
        }
        parts.push(entry.path());
    }
    if (!parts.is_empty() || owner.try_exists()?)
        && (open_existing(&owner, false)?.metadata()?.len() != MAGIC.len() as u64
            || read(&owner)? != MAGIC)
    {
        return Err(invalid("unexpected rotation owner"));
    }
    for path in parts {
        fs::remove_file(path)?;
    }
    match open_existing(&owner, false) {
        Ok(file) => {
            drop(file);
            fs::remove_file(owner)
        }
        Err(e) if e.kind() == ErrorKind::NotFound => Ok(()),
        Err(e) => Err(e),
    }
}

// 在独立测试进程内通过正式准备与提交函数生成磁盘状态，随后由测试强制退出。
#[cfg(test)]
pub(crate) fn interrupted_image(store: &Hybrid, password: &str, point: &str) -> io::Result<()> {
    let _lock = writer_lock(&store.user)?;
    let seal = store.seal.as_ref().unwrap();
    let device = vault::device_id(&store.user, &seal.user(), &seal.workspace())?;
    let mut next = [0; 32];
    crate::crypto::random_bytes(&mut next)?;
    let (_, wrapped) = vault::prepare_rewrap(
        &store.user,
        &seal.user(),
        &seal.workspace(),
        password,
        &next,
        0,
        device,
    )?;
    prepare(store, &seal.export_dek()?, &next, &wrapped)?;
    if point == "draft" {
        return Ok(());
    }
    commit(&store.user)?;
    let stage = store.user.child(STAGE.as_ref(), false, true)?;
    let bytes = read(&stage.io_path().join("commit"))?;
    for row in bytes[4..bytes.len() - 32].as_chunks::<ENTRY>().0 {
        let item = Item(row[0], u32::from_le_bytes(row[1..5].try_into().unwrap()));
        let source = item.staged(&stage);
        files::replace_file(&source, &item.path(&store.user, &store.dirs)?)?;
        if point == "partial" || point == "corrupt" {
            break;
        }
    }
    Ok(())
}

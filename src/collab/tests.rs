use super::{client::*, protocol::*, server::*, store::HubStore};
use crate::database::{self, shared};
use crate::models::*;
use std::{fs, path::PathBuf};
use uuid::Uuid;

pub(super) struct Lab {
    pub root: PathBuf,
    pub group: GroupInfo,
    pub owner: UserIdentity,
    pub user: UserIdentity,
}
impl Lab {
    pub fn new() -> Self {
        let root = std::env::temp_dir().join(format!("vault-hub-{}", Uuid::new_v4()));
        let identity = |name: &str| UserIdentity {
            user_id: Uuid::new_v4().to_string(),
            user_name: name.into(),
            user_color: "#CC785C".into(),
        };
        Self {
            root,
            group: GroupInfo {
                id: Uuid::new_v4().to_string(),
                name: "Test lab".into(),
                role: "host".into(),
                host_addr: "127.0.0.1:0".into(),
                pin: "000017".into(),
                access_token: Uuid::new_v4().to_string(),
                last_seq: 0,
                created_at: now(),
            },
            owner: identity("Host"),
            user: identity("研究员"),
        }
    }

    fn member(&self, user: &UserIdentity) -> OnlineMember {
        OnlineMember {
            user_id: user.user_id.clone(),
            user_name: user.user_name.clone(),
            user_color: user.user_color.clone(),
            active_paper_id: None,
            active_page: None,
        }
    }

    fn folder(&self, name: &str) -> GroupFolder {
        GroupFolder {
            id: Uuid::new_v4().to_string(),
            group_id: self.group.id.clone(),
            name: name.into(),
            parent_id: None,
            updated_at: now(),
            deleted_at: None,
            sort_order: 0,
        }
    }

    fn paper(&self, hash: String) -> GroupPaper {
        GroupPaper {
            id: Uuid::new_v4().to_string(),
            group_id: self.group.id.clone(),
            folder_id: None,
            sha256: hash,
            title: "Fixture".into(),
            authors: String::new(),
            year: String::new(),
            journal: String::new(),
            doi: String::new(),
            abstract_text: String::new(),
            uploaded_by_id: "spoofed".into(),
            uploaded_by_name: "spoofed".into(),
            local_cached_path: "not a wire field".into(),
            updated_at: now(),
            deleted_at: None,
        }
    }
}
impl Drop for Lab {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.root);
    }
}

const BYTES: &[u8] = include_bytes!("../../tests/fixtures/two-pages.pdf");
#[test]
fn hub_commits_once_rejects_cycles_and_enforces_trash_ownership_after_restart() {
    let lab = Lab::new();
    let mut store =
        HubStore::open(&lab.root, lab.group.clone(), lab.owner.user_id.clone()).unwrap();
    let peer = lab.member(&lab.user);
    let owner = lab.member(&lab.owner);
    let make_id = || Uuid::new_v4().to_string();
    let req = make_id();
    let root = lab.folder("Root");
    let msg = SyncPayload::FolderUpsert {
        folder: root.clone(),
    };
    let (e1, created) = store.commit(&peer, req.clone(), msg.clone()).unwrap();
    assert!(created);
    assert!(!store.commit(&peer, req, msg).unwrap().1);
    let mut child = lab.folder("Child");
    child.parent_id = Some(root.id.clone());
    let (e2, _) = store
        .commit(
            &peer,
            make_id(),
            SyncPayload::FolderUpsert {
                folder: child.clone(),
            },
        )
        .unwrap();
    let mut cyclic = root.clone();
    cyclic.parent_id = Some(child.id.clone());
    assert!(store
        .commit(
            &peer,
            make_id(),
            SyncPayload::FolderUpsert { folder: cyclic }
        )
        .is_err());

    let replica = rusqlite::Connection::open_in_memory().unwrap();
    database::initialize(&replica).unwrap();
    shared::save_group(&replica, &lab.group).unwrap();
    let mut gap = e2.clone();
    gap.seq = 3;
    assert!(shared::apply_batch(&replica, &lab.group.id, &[e1.clone(), gap]).is_err());
    assert!(shared::folders(&replica, &lab.group.id).unwrap().is_empty());
    assert!(shared::apply(&replica, &lab.group.id, &e2).is_err());
    assert_eq!(database::groups(&replica).unwrap()[0].last_seq, 0);
    assert!(shared::apply(&replica, &lab.group.id, &e1).unwrap());
    assert!(!shared::apply(&replica, &lab.group.id, &e1).unwrap());
    assert!(shared::apply(&replica, &lab.group.id, &e2).unwrap());

    let hash = "b".repeat(64);
    fs::write(store.files.join(format!("{hash}.pdf")), BYTES).unwrap();
    let mut paper = lab.paper(hash.clone());
    paper.folder_id = Some(child.id.clone());
    store
        .commit(
            &peer,
            make_id(),
            SyncPayload::PaperUpsert {
                paper: paper.clone(),
            },
        )
        .unwrap();
    let saved = shared::paper(&store.db, &lab.group.id, &paper.id)
        .unwrap()
        .unwrap();
    assert_eq!(saved.uploaded_by_id, peer.user_id);
    assert!(saved.local_cached_path.is_empty());
    let stranger = OnlineMember {
        user_id: make_id(),
        ..peer.clone()
    };
    paper.deleted_at = Some(now());
    assert!(store
        .commit(
            &stranger,
            make_id(),
            SyncPayload::PaperUpsert {
                paper: paper.clone()
            }
        )
        .is_err());
    store
        .commit(
            &peer,
            make_id(),
            SyncPayload::PaperUpsert {
                paper: paper.clone(),
            },
        )
        .unwrap();
    let purge = SyncPayload::PaperPurge { paper_id: paper.id };
    assert!(store.commit(&stranger, make_id(), purge.clone()).is_err());
    drop(store);
    let mut store =
        HubStore::open(&lab.root, lab.group.clone(), lab.owner.user_id.clone()).unwrap();
    assert_eq!(
        store
            .since(2)
            .unwrap()
            .iter()
            .map(|e| e.seq)
            .collect::<Vec<_>>(),
        [3, 4]
    );
    assert_eq!(store.commit(&owner, make_id(), purge).unwrap().0.seq, 5);
    assert!(!store.files.join(format!("{hash}.pdf")).exists());
    assert!(shared::papers(&store.db, &lab.group.id).unwrap().is_empty());
}

#[test]
fn hub_http_auth_large_upload_hash_dedup_range_and_resumed_download() {
    let lab = Lab::new();
    let hub = start_hub(lab.group.clone(), lab.owner.clone(), lab.root.clone(), 0).unwrap();
    let addr = &hub.bind_addr;
    let mut request = JoinRequest {
        pin: "000018".into(),
        resume_token: None,
        user_id: lab.user.user_id.clone(),
        user_name: lab.user.user_name.clone(),
        user_color: lab.user.user_color.clone(),
    };
    assert!(join_group(addr, &request).is_err());
    request.pin = lab.group.pin.clone();
    let response = join_group(addr, &request).unwrap();
    let token = &response.token;
    assert_ne!(token, &lab.group.access_token);
    assert!(join_group(addr, &request).is_err());
    request.resume_token = Some(token.clone());
    assert_eq!(join_group(addr, &request).unwrap().token, *token);
    assert!(fetch_sync_events(addr, "bad", 0).is_err());
    assert!(fetch_sync_events(addr, token, 0).unwrap().is_empty());
    let source = lab.root.join("test.pdf");
    let mut bytes = BYTES.to_vec();
    bytes.resize(2_500_000, b' ');
    fs::write(&source, &bytes).unwrap();
    let hash = crate::pdf_tools::file_hash(&source).unwrap();
    let bad = upload_group_pdf(addr, token, &"0".repeat(64), &source, |_, _| {});
    assert!(bad.unwrap_err().contains("422"));
    upload_group_pdf(addr, token, &hash, &source, |_, _| {}).unwrap();
    upload_group_pdf(addr, token, &hash, &source, |_, _| {}).unwrap();
    assert_eq!(fs::read_dir(lab.root.join("files")).unwrap().count(), 1);
    super::transport::run(async {
        let req = hyper::Request::get(format!("/api/files/{hash}"))
            .header("Host", addr)
            .header("X-Group-Token", token)
            .header("Range", "bytes=0-4")
            .body(axum::body::Body::empty())
            .unwrap();
        let check = super::transport::request(addr, req).await?;
        assert_eq!(check.status(), 206);
        let prefix = axum::body::to_bytes(axum::body::Body::new(check.into_body()), 5)
            .await
            .unwrap();
        assert_eq!(prefix.as_ref(), b"%PDF-");
        Ok(())
    })
    .unwrap();
    let dest = lab.root.join("cached.pdf");
    fs::write(dest.with_extension("part"), &bytes[..2048]).unwrap();
    let mut progress = vec![];
    download_group_pdf(addr, token, &hash, &dest, |n, _| progress.push(n)).unwrap();
    assert_eq!(progress[0], 2048);
    assert_eq!(fs::read(dest).unwrap(), bytes);
    drop(hub);
}

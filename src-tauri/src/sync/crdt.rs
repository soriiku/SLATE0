use crate::error::{AppError, AppResult};
use serde::{Deserialize, Serialize};
use yrs::{
    updates::decoder::Decode, updates::encoder::Encode, Doc, GetString, Map, MapRef, ReadTxn,
    StateVector, Text, TextRef, Transact, Update,
};

const META_MAP: &str = "meta";
const BODY_TEXT: &str = "body";

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct MergedNoteFields {
    pub note_id: String,
    pub title: String,
    pub doc_type: String,
    pub content: String,
    pub paper_style: String,
    pub is_pinned: bool,
    pub updated_at: String,
    pub deleted_at: Option<String>,
}

pub struct CrdtUpdateResult {
    pub full_state: Vec<u8>,
    pub state_vector: Vec<u8>,
    pub delta_update: Vec<u8>,
}

fn load_doc(existing_state: Option<&[u8]>) -> AppResult<Doc> {
    let doc = Doc::new();
    if let Some(bytes) = existing_state {
        if !bytes.is_empty() {
            let update = Update::decode_v1(bytes)
                .map_err(|_| AppError::Sync("Corrupted CRDT state.".into()))?;
            let mut txn = doc.transact_mut();
            txn.apply_update(update)
                .map_err(|_| AppError::Sync("Failed to apply CRDT state.".into()))?;
        }
    }
    Ok(doc)
}

fn ensure_meta(doc: &Doc) -> (MapRef, TextRef) {
    (doc.get_or_insert_map(META_MAP), doc.get_or_insert_text(BODY_TEXT))
}

/// Applies local note changes to a Yjs (`yrs`) CRDT document and returns both full state
/// and the minimal binary diff update since the previous state vector.
pub fn apply_local_note_update(
    existing_state: Option<&[u8]>,
    fields: &MergedNoteFields,
) -> AppResult<CrdtUpdateResult> {
    let doc = load_doc(existing_state)?;
    let (meta, body) = ensure_meta(&doc);

    let prev_sv = {
        let txn = doc.transact();
        txn.state_vector()
    };

    {
        let mut txn = doc.transact_mut();
        let set_if_changed = |txn: &mut yrs::TransactionMut, key: &str, val: &str| {
            let cur = meta.get(txn, key).map(|v| v.to_string(txn));
            if cur.as_deref() != Some(val) {
                meta.insert(txn, key, val);
            }
        };
        set_if_changed(&mut txn, "note_id", fields.note_id.as_str());
        set_if_changed(&mut txn, "title", fields.title.as_str());
        set_if_changed(&mut txn, "doc_type", fields.doc_type.as_str());
        set_if_changed(&mut txn, "paper_style", fields.paper_style.as_str());
        set_if_changed(&mut txn, "is_pinned", if fields.is_pinned { "1" } else { "0" });
        set_if_changed(&mut txn, "updated_at", fields.updated_at.as_str());
        set_if_changed(&mut txn, "deleted_at", fields.deleted_at.as_deref().unwrap_or(""));

        let current_body = body.get_string(&txn);
        if current_body != fields.content {
            let cur_len = current_body.encode_utf16().count() as u32;
            if cur_len > 0 {
                body.remove_range(&mut txn, 0, cur_len);
            }
            if !fields.content.is_empty() {
                body.insert(&mut txn, 0, &fields.content);
            }
        }
    }

    let txn = doc.transact();
    let delta_update = txn.encode_diff_v1(&prev_sv);
    let full_state = txn.encode_state_as_update_v1(&StateVector::default());
    let state_vector = txn.state_vector().encode_v1();

    Ok(CrdtUpdateResult {
        full_state,
        state_vector,
        delta_update,
    })
}

/// Merges a remote `yrs` CRDT delta into the local document state without creating conflicted copies.
pub fn merge_remote_delta(
    local_state: Option<&[u8]>,
    remote_delta: &[u8],
) -> AppResult<(Vec<u8>, Vec<u8>, MergedNoteFields)> {
    let doc = load_doc(local_state)?;
    let (meta, body) = ensure_meta(&doc);

    let update = Update::decode_v1(remote_delta)
        .map_err(|_| AppError::Sync("Invalid remote CRDT delta.".into()))?;
    {
        let mut txn = doc.transact_mut();
        txn.apply_update(update)
            .map_err(|_| AppError::Sync("Failed to apply remote CRDT delta.".into()))?;
    }

    let txn = doc.transact();
    let get_str = |k: &str| -> String {
        meta.get(&txn, k)
            .map(|v| v.to_string(&txn))
            .unwrap_or_default()
    };

    let deleted_raw = get_str("deleted_at");
    let merged = MergedNoteFields {
        note_id: get_str("note_id"),
        title: get_str("title"),
        doc_type: {
            let dt = get_str("doc_type");
            if matches!(dt.as_str(), "rich" | "markdown" | "latex") {
                dt
            } else {
                "rich".to_string()
            }
        },
        content: body.get_string(&txn),
        paper_style: {
            let ps = get_str("paper_style");
            if matches!(ps.as_str(), "blank" | "dot" | "grid" | "lined") {
                ps
            } else {
                "dot".to_string()
            }
        },
        is_pinned: get_str("is_pinned") == "1",
        updated_at: get_str("updated_at"),
        deleted_at: if deleted_raw.is_empty() {
            None
        } else {
            Some(deleted_raw)
        },
    };

    let full_state = txn.encode_state_as_update_v1(&StateVector::default());
    let state_vector = txn.state_vector().encode_v1();
    Ok((full_state, state_vector, merged))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn merges_two_offline_devices_via_yrs() {
        let base = MergedNoteFields {
            note_id: "01J00000000000000000000001".into(),
            title: "Shared Spec".into(),
            doc_type: "markdown".into(),
            content: "Line 1".into(),
            paper_style: "dot".into(),
            is_pinned: false,
            updated_at: "2026-12-26T00:00:00Z".into(),
            deleted_at: None,
        };
        let init = apply_local_note_update(None, &base).unwrap();

        // Device A edits content
        let mut dev_a = base.clone();
        dev_a.content = "Line 1\nFrom Mac".into();
        let res_a = apply_local_note_update(Some(&init.full_state), &dev_a).unwrap();

        // Device B pins & changes paper style concurrently while offline
        let mut dev_b = base.clone();
        dev_b.is_pinned = true;
        dev_b.paper_style = "grid".into();
        let res_b = apply_local_note_update(Some(&init.full_state), &dev_b).unwrap();

        // Merge B's delta into A — both changes converge cleanly
        let (_state, _sv, merged) = merge_remote_delta(Some(&res_a.full_state), &res_b.delta_update).unwrap();
        assert_eq!(merged.is_pinned, true);
        assert_eq!(merged.paper_style, "grid");
        assert!(merged.content.contains("From Mac"));
    }
}

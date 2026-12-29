//! Bounded, deterministic search index for strings/constants/patterns (PHASE-04.05.004).

use app_domain::StringRecord;
use intermediate_representation::{IrFunction, IrOp, Value, VarNode};
use serde::{Deserialize, Serialize};
use shared_types::{ImageId, Rva};
use std::collections::{BTreeMap, BTreeSet};

/// Searchable document.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct SearchDocument {
    /// Stable document id.
    pub id: String,
    /// Document kind (`string`, `constant`, `pattern`).
    pub kind: String,
    /// Search text.
    pub text: String,
    /// Owning image.
    pub image_id: Option<ImageId>,
    /// Address, when address anchored.
    pub rva: Option<Rva>,
}

/// Ranked search result.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct SearchHit {
    /// Document.
    pub document: SearchDocument,
    /// Simple relevance score: exact token > substring.
    pub score: u32,
}

/// In-memory inverted index. Keys and output order are sorted for stable IPC.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct SearchIndex {
    /// Documents by id.
    pub documents: BTreeMap<String, SearchDocument>,
    /// Lowercase token → document ids.
    pub tokens: BTreeMap<String, BTreeSet<String>>,
}

impl SearchIndex {
    /// Insert or replace a document.
    pub fn upsert(&mut self, document: SearchDocument) {
        if let Some(old) = self.documents.insert(document.id.clone(), document.clone()) {
            for token in tokenize(&old.text) {
                if let Some(ids) = self.tokens.get_mut(&token) {
                    ids.remove(&old.id);
                    if ids.is_empty() {
                        self.tokens.remove(&token);
                    }
                }
            }
        }
        for token in tokenize(&document.text) {
            self.tokens.entry(token).or_default().insert(document.id.clone());
        }
    }

    /// Remove one document.
    pub fn remove(&mut self, id: &str) -> bool {
        let Some(old) = self.documents.remove(id) else {
            return false;
        };
        for token in tokenize(&old.text) {
            if let Some(ids) = self.tokens.get_mut(&token) {
                ids.remove(id);
                if ids.is_empty() {
                    self.tokens.remove(&token);
                }
            }
        }
        true
    }

    /// Search by all query tokens, with deterministic ranking.
    pub fn query(&self, query: &str, limit: usize) -> Vec<SearchHit> {
        let terms = tokenize(query);
        if terms.is_empty() || limit == 0 {
            return Vec::new();
        }
        let mut term_sets = terms.iter().filter_map(|term| self.tokens.get(term));
        let Some(first) = term_sets.next() else {
            return Vec::new();
        };
        let ids: BTreeSet<String> = term_sets.fold(first.clone(), |ids, term_ids| {
            ids.intersection(term_ids).cloned().collect()
        });
        let mut hits: Vec<SearchHit> = ids
            .into_iter()
            .filter_map(|id| {
                let document = self.documents.get(&id)?.clone();
                let lower = document.text.to_lowercase();
                let exact = terms.iter().filter(|term| lower.contains(*term)).count() as u32;
                Some(SearchHit {
                    document,
                    score: exact,
                })
            })
            .collect();
        hits.sort_by(|a, b| b.score.cmp(&a.score).then_with(|| a.document.id.cmp(&b.document.id)));
        hits.truncate(limit);
        hits
    }
}

/// Index extracted strings.
pub fn index_strings(index: &mut SearchIndex, strings: &[StringRecord]) {
    for string in strings {
        index.upsert(SearchDocument {
            id: format!("string:{}:{:#x}", string.image_id, string.rva.as_u64()),
            kind: "string".into(),
            text: string.text.clone(),
            image_id: Some(string.image_id),
            rva: Some(string.rva),
        });
    }
}

/// Index integer constants appearing in a function's IR.
pub fn index_constants(index: &mut SearchIndex, function: &IrFunction) {
    let mut constants = BTreeSet::new();
    for block in &function.blocks {
        for op in &block.instrs {
            collect_constants(op, &mut constants);
        }
    }
    for (value, width) in constants {
        index.upsert(SearchDocument {
            id: format!("constant:{}:{}:{value}:{width}", function.entry.image, function.entry.rva.as_u64()),
            kind: "constant".into(),
            text: format!("{value:#x} {value}"),
            image_id: Some(function.entry.image),
            rva: Some(function.entry.rva),
        });
    }
}

fn collect_constants(op: &IrOp, out: &mut BTreeSet<(u128, u32)>) {
    let mut value = Vec::new();
    match op {
        IrOp::Copy { src, .. } | IrOp::Load { src, .. } => value.push(src),
        IrOp::Store { dst, src } => {
            value.push(dst);
            value.push(src);
        }
        IrOp::Call { args, .. } => value.extend(args),
        IrOp::Branch { cond, .. } => {
            if let Some(cond) = cond {
                value.push(cond);
            }
        }
        IrOp::Return { values } => value.extend(values),
        IrOp::Phi { ins, .. } => value.extend(ins.iter().map(|(_, value)| value)),
        IrOp::SideEffect { .. } => {}
    }
    for current in value {
        collect_value_constants(current, out);
    }
}

fn collect_value_constants(value: &Value, out: &mut BTreeSet<(u128, u32)>) {
    match value {
        Value::Var(VarNode::Const { value, width, .. }) => {
            out.insert((*value, *width));
        }
        Value::Var(_) => {}
        Value::BinOp { lhs, rhs, .. } => {
            collect_value_constants(lhs, out);
            collect_value_constants(rhs, out);
        }
        Value::UnaryOp { value, .. } | Value::Cast { from: value, .. } => {
            collect_value_constants(value, out)
        }
    }
}

fn tokenize(text: &str) -> Vec<String> {
    text.split(|ch: char| !ch.is_ascii_alphanumeric() && ch != '_' && ch != 'x')
        .filter(|part| !part.is_empty())
        .map(str::to_lowercase)
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use shared_types::ImageId;

    #[test]
    fn string_search_is_reproducible() {
        let image = ImageId::new();
        let mut index = SearchIndex::default();
        index_strings(
            &mut index,
            &[StringRecord {
                image_id: image,
                rva: Rva(0x2000),
                len: 5,
                encoding: "ascii".into(),
                text: "Open File".into(),
                entropy: 2.0,
            }],
        );
        let hits = index.query("open", 10);
        assert_eq!(hits.len(), 1);
        assert_eq!(hits[0].document.kind, "string");
        assert!(index.query("missing", 10).is_empty());
    }
}

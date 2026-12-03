//! ABI v1 and the corresponding debugger views. Special tags are confined to
//! output. The private field name of a single-field collection is immaterial.
use super::*;

impl Value {
    // Keep the original wire/debug view of the bundled source declaration.
    pub(super) fn range_bounds(&self) -> Option<(&BigInt, &BigInt)> {
        let Self::Record(Some(id), fields) = self else {
            return None;
        };
        if id != crate::RANGE_TYPE || fields.len() != 2 {
            return None;
        }
        match (fields.get("start"), fields.get("end")) {
            (Some(Self::Int(start)), Some(Self::Int(end))) => Some((start, end)),
            _ => None,
        }
    }
    /// Preserve the ABI v1 Set tag only for the source set representation.
    pub(super) fn set_members(&self) -> Option<&IndexMap<Value, Value>> {
        let Self::Record(Some(id), fields) = self else {
            return None;
        };
        if id != "std/collections/set.rl::Set" || fields.len() != 1 {
            return None;
        }
        let Self::OrderedMap(entries) = fields.values().next()? else {
            return None;
        };
        entries
            .values()
            .all(|v| matches!(v, Self::Unit))
            .then_some(entries)
    }

    pub fn encode(&self) -> Option<Json> {
        use Value::*;
        fn list(vals: &[Value]) -> Option<Vec<Json>> {
            vals.iter().map(Value::encode).collect()
        }
        Some(match self {
            Unit => json!({"Unit":null}),
            Bool(b) => json!({"Bool":b}),
            Int(n) => json!({"Int":n.to_string()}),
            Char(c) => json!({"Char":c}),
            Tuple(xs) => json!({"Tuple":list(xs)?}),
            Array(xs) => json!({"List":list(xs)?}),
            OrderedMap(xs) => {
                json!({"Map":xs.iter().map(|(k,v)|Some([k.encode()?,v.encode()?])).collect::<Option<Vec<_>>>()?})
            }
            Record(name, fields) => {
                if let Some((text, _)) = self.as_text() {
                    return Some(json!({"Text": text.as_ref()}));
                }
                if let Some(entries) = self.set_members() {
                    return Some(
                        json!({"Set":entries.keys().map(Value::encode).collect::<Option<Vec<_>>>()?}),
                    );
                }
                if let Some((lo, hi)) = self.range_bounds() {
                    return Some(json!({"Range":[lo.to_string(),hi.to_string()]}));
                }
                // ABI v1 preserves its Grid tag for the bundled nominal record.
                // Replacement library declarations may have a different shape.
                if let (Some("std/grid/grid.rl::Grid"), Some(Array(rows)), 1) =
                    (name.as_deref(), fields.values().next(), fields.len())
                {
                    let encoded: Option<Vec<_>> = rows
                        .iter()
                        .map(|row| match row {
                            Array(cells) => list(cells),
                            _ => None,
                        })
                        .collect();
                    if let Some(rows) = encoded {
                        return Some(json!({"Grid":rows}));
                    }
                }
                json!({"Record":{"type":name,"fields":fields.iter().map(|(k,v)|Some((k.clone(),v.encode()?))).collect::<Option<BTreeMap<_,_>>>()?}})
            }
            Variant(id, tag, args) => json!({"Variant":{"type":id,"tag":tag,"args":list(args)?}}),
            _ => return None,
        })
    }
}

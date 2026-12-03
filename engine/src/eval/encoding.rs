//! Structured results and explicit formatting use checked owner methods.
//! Debugger snapshots take a separate, non-executing path.
use super::*;

impl Context<'_> {
    fn project(&mut self, v: &Value, mode: Output, site: Range) -> EvalResult<Option<Value>> {
        let id = match v {
            Value::Record(Some(id), _) | Value::Variant(id, ..) => id,
            _ => return Ok(None),
        };
        let Some(&slot) = self
            .program
            .output
            .get(&mode)
            .and_then(|slots| slots.get(id))
        else {
            return Ok(None);
        };
        let method = self.extensions[slot].clone();
        if mode == Output::Encode {
            return self.call(method, vec![v.clone()], site).map(Some);
        }
        // A display method may interpolate its children, but interpolating the
        // same receiver through the same formatter would re-enter it forever.
        if self
            .formatting
            .iter()
            .any(|(active, value)| *active == slot && value == v)
        {
            return Err(self
                .error(site, "requirement", "recursive output formatting")
                .into());
        }
        self.formatting.push((slot, v.clone()));
        let result = self.call(method, vec![v.clone()], site);
        self.formatting.pop();
        result.map(Some)
    }

    pub(super) fn encode(&mut self, value: &Value, site: Range) -> EvalResult<Json> {
        use Value::*;
        if let Some((text, _)) = value.as_text() {
            return Ok(json!({"Text": text.as_ref()}));
        }
        if let Some(result) = self.project(value, Output::Encode, site)? {
            return self.encode(&result, site);
        }
        let private_records = &self.program.private_records;
        let mut list = |xs: &[Value]| {
            xs.iter()
                .map(|v| self.encode(v, site))
                .collect::<EvalResult<Vec<_>>>()
        };
        Ok(match value {
            Unit => json!({"Unit":null}),
            Bool(b) => json!({"Bool":b}),
            Int(n) => json!({"Int":n.to_string()}),
            Char(c) => json!({"Char":c}),
            Tuple(xs) => json!({"Tuple":list(xs)?}),
            Array(xs) => json!({"List":list(xs)?}),
            OrderedMap(xs) => {
                let mut pairs = Vec::with_capacity(xs.len());
                for (k, v) in xs.iter() {
                    pairs.push([self.encode(k, site)?, self.encode(v, site)?]);
                }
                json!({"Map":pairs})
            }
            Record(name, fields)
                if !name
                    .as_ref()
                    .is_some_and(|id| private_records.contains_key(id)) =>
            {
                let mut encoded = BTreeMap::new();
                for (key, field) in fields.iter() {
                    encoded.insert(key, self.encode(field, site)?);
                }
                json!({"Record":{"type":name,"fields":encoded}})
            }
            Variant(id, tag, args) => json!({"Variant":{"type":id,"tag":tag,"args":list(args)?}}),
            _ => {
                return Err(self
                    .error(site, "type", "value has no checked encoding")
                    .into())
            }
        })
    }

    pub(super) fn interpolate(
        &mut self,
        value: &Value,
        mode: Output,
        site: Range,
        out: &mut String,
    ) -> EvalResult<()> {
        use Value::*;
        if let Some(result) = self.project(value, mode, site)? {
            let (text, _) = result
                .as_text()
                .ok_or_else(|| self.error(site, "type", "formatter must return Text"))?;
            out.push_str(text);
            return Ok(());
        }
        if mode == Output::Debug {
            out.push_str(&debug::preview(value, Some(self.program), 0));
            return Ok(());
        }
        if let Some((text, _)) = value.as_text() {
            out.push_str(text);
            return Ok(());
        }
        let separate = |i: usize, out: &mut String| {
            if i != 0 {
                out.push_str(", ");
            }
        };
        match value {
            Unit => out.push_str("()"),
            Bool(b) => out.push_str(if *b { "true" } else { "false" }),
            Char(ch) => out.push(*ch),
            Int(i) => out.push_str(&i.to_string()),
            OrderedMap(entries) => {
                out.push('{');
                for (i, (key, item)) in entries.iter().enumerate() {
                    separate(i, out);
                    self.interpolate(key, mode, site, out)?;
                    out.push_str(": ");
                    self.interpolate(item, mode, site, out)?;
                }
                out.push('}');
            }
            Record(id, fields) => {
                if let Some(id) = id {
                    if self.program.private_records.contains_key(id) {
                        return Err(self
                            .error(site, "type", "opaque value has no display method")
                            .into());
                    }
                    out.push_str(id.rsplit("::").next().unwrap());
                }
                out.push('{');
                for (i, (key, item)) in fields.iter().enumerate() {
                    separate(i, out);
                    out.push_str(key);
                    out.push_str(": ");
                    self.interpolate(item, mode, site, out)?;
                }
                out.push('}');
            }
            _ => {
                let (open, items, close): (char, &[Value], char) = match value {
                    Tuple(xs) => ('(', xs, ')'),
                    Array(xs) => ('[', xs, ']'),
                    Variant(_, tag, args) => {
                        out.push_str(tag);
                        if args.is_empty() {
                            return Ok(());
                        }
                        ('(', args, ')')
                    }
                    _ => {
                        return Err(self
                            .error(site, "type", "value has no checked display")
                            .into())
                    }
                };
                out.push(open);
                for (i, item) in items.iter().enumerate() {
                    separate(i, out);
                    self.interpolate(item, mode, site, out)?;
                }
                out.push(close);
            }
        }
        Ok(())
    }
}
